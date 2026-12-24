//! What the setup does to the PC: files, shortcuts, the Apps & Features entry.

use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use flate2::read::DeflateDecoder;
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KNOWN_FOLDER_FLAG,
};

use crate::strings::{Lang, Strings};

const PAYLOAD_DEFLATE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/GuguClient.deflate"));
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_REG_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\GuguClient";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Time the launcher gets to save and quit by itself during an auto-update.
const EXIT_GRACE: Duration = Duration::from_secs(10);

pub struct Options {
    /// Wanted (desktop, Start Menu) shortcuts; `None` leaves them as they are.
    pub shortcuts: Option<(bool, bool)>,
    /// The launcher asked for this update and is closing on its own.
    pub wait_for_exit: bool,
}

impl Options {
    pub fn update() -> Self {
        Self { shortcuts: None, wait_for_exit: true }
    }
}

pub fn detect_language() -> Lang {
    const LOCALE_NAME_MAX_LENGTH: usize = 85;
    let mut buf = [0u16; LOCALE_NAME_MAX_LENGTH];
    let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if len > 1 {
        let locale = String::from_utf16_lossy(&buf[..(len as usize - 1)]).to_lowercase();
        if locale.starts_with("pt") {
            return Lang::PtBr;
        }
        if locale.starts_with("es") {
            return Lang::Es;
        }
    }
    Lang::En
}

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let raw: PWSTR = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        s.map(PathBuf::from)
    }
}

fn install_dir() -> PathBuf {
    known_folder(&FOLDERID_LocalAppData)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"))
        .join("GuguClient")
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    Some(known_folder(&FOLDERID_Desktop)?.join("Gugu Client.lnk"))
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    Some(known_folder(&FOLDERID_Programs)?.join("Gugu Client.lnk"))
}

fn data_dir() -> Option<PathBuf> {
    Some(known_folder(&FOLDERID_Profile)?.join(".gugu-for-roblox"))
}

/// Ids of the running launcher processes.
fn client_pids() -> Vec<u32> {
    let mut pids = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return pids };
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry).is_ok();
        while more {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case("GuguClient.exe") {
                pids.push(entry.th32ProcessID);
            }
            more = Process32NextW(snap, &mut entry).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    pids
}

fn stop_client(grace: Option<Duration>) {
    if let Some(grace) = grace {
        let started = Instant::now();
        while started.elapsed() < grace && !client_pids().is_empty() {
            std::thread::sleep(Duration::from_millis(150));
        }
    }
    for pid in client_pids() {
        unsafe {
            if let Ok(process) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) {
                let _ = TerminateProcess(process, 0);
                let _ = WaitForSingleObject(process, 3000);
                let _ = CloseHandle(process);
            }
        }
    }
}

/// `(desktop, Start Menu)` shortcuts present now.
pub fn existing_shortcuts() -> (bool, bool) {
    let exists = |path: Option<PathBuf>| path.is_some_and(|p| p.exists());
    (exists(desktop_shortcut_path()), exists(start_menu_shortcut_path()))
}

pub fn is_installed() -> bool {
    install_dir().join("GuguClient.exe").is_file()
}

pub fn launch_client() {
    let dir = install_dir();
    let _ = Command::new(dir.join("GuguClient.exe")).current_dir(&dir).spawn();
}

/// Writes next to `path` and swaps, so a failure never leaves half a file.
/// An antivirus may hold the old file for a moment, hence the retries.
fn replace_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let fresh = path.with_extension("exe.new");
    let failed = |error: std::io::Error| format!("{}: {error}", path.display());
    fs::write(&fresh, bytes).map_err(failed)?;
    let mut attempt = 0;
    loop {
        match fs::rename(&fresh, path) {
            Ok(()) => return Ok(()),
            Err(_) if attempt < 20 => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(error) => {
                let _ = fs::remove_file(&fresh);
                return Err(failed(error));
            }
        }
    }
}

fn create_shortcut(target: &Path, shortcut: &Path, description: &str) -> Result<(), String> {
    if let Some(parent) = shortcut.parent() {
        let _ = fs::create_dir_all(parent);
    }
    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();
        let res = (|| -> Result<(), String> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| e.to_string())?;
            let target_w = to_wide(&target.to_string_lossy());
            let dir_w = to_wide(
                &target
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
            let desc_w = to_wide(description);
            link.SetPath(PCWSTR(target_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetWorkingDirectory(PCWSTR(dir_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetDescription(PCWSTR(desc_w.as_ptr()))
                .map_err(|e| e.to_string())?;
            link.SetIconLocation(PCWSTR(target_w.as_ptr()), 0)
                .map_err(|e| e.to_string())?;

            let persist: IPersistFile = link.cast().map_err(|e| e.to_string())?;
            let shortcut_w = to_wide(&shortcut.to_string_lossy());
            persist
                .Save(PCWSTR(shortcut_w.as_ptr()), true)
                .map_err(|e| e.to_string())?;
            Ok(())
        })();
        if should_uninit {
            CoUninitialize();
        }
        res
    }
}

fn reg_set_sz(key: HKEY, name: &str, val: &str) {
    let name_w = to_wide(name);
    let val_w = to_wide(val);
    let bytes = unsafe {
        std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2)
    };
    unsafe {
        let _ = RegSetValueExW(key, PCWSTR(name_w.as_ptr()), Some(0), REG_SZ, Some(bytes));
    }
}

fn reg_set_dword(key: HKEY, name: &str, val: u32) {
    let name_w = to_wide(name);
    let bytes = val.to_le_bytes();
    unsafe {
        let _ = RegSetValueExW(
            key,
            PCWSTR(name_w.as_ptr()),
            Some(0),
            REG_DWORD,
            Some(&bytes),
        );
    }
}

fn register_uninstall_entry(dir: &Path, client_exe: &Path, uninstaller: &Path, raw_size: usize) {
    unsafe {
        let subkey = to_wide(UNINSTALL_REG_SUBKEY);
        let mut hkey = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .is_ok()
        {
            reg_set_sz(hkey, "DisplayName", "Gugu Client for Roblox");
            reg_set_sz(hkey, "DisplayVersion", APP_VERSION);
            reg_set_sz(hkey, "Publisher", "guguloso");
            reg_set_sz(hkey, "InstallLocation", &dir.to_string_lossy());
            reg_set_sz(hkey, "DisplayIcon", &client_exe.to_string_lossy());
            reg_set_sz(
                hkey,
                "UninstallString",
                &format!("\"{}\" --uninstall", uninstaller.display()),
            );
            reg_set_sz(
                hkey,
                "QuietUninstallString",
                &format!("\"{}\" --uninstall --silent", uninstaller.display()),
            );
            reg_set_sz(
                hkey,
                "URLInfoAbout",
                "https://github.com/guguloso/guguclient",
            );
            reg_set_dword(hkey, "NoModify", 1);
            reg_set_dword(hkey, "NoRepair", 1);
            let kb = ((raw_size / 1024) as u32).max(23_000);
            reg_set_dword(hkey, "EstimatedSize", kb);
            let _ = RegCloseKey(hkey);
        }
    }
}

fn remove_uninstall_entry() {
    unsafe {
        let subkey = to_wide(UNINSTALL_REG_SUBKEY);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()));
    }
}

fn sync_shortcut(path: Option<PathBuf>, wanted: bool, client: &Path) -> Result<(), String> {
    let Some(path) = path else { return Ok(()) };
    if wanted {
        return create_shortcut(client, &path, "Gugu Client for Roblox");
    }
    let _ = fs::remove_file(path);
    Ok(())
}

pub fn perform_install<F: Fn(i32, &str)>(options: Options, s: &Strings, report: F) -> Result<(), String> {
    // Unpack first: a damaged setup must not close or touch the installed app.
    let mut bytes = Vec::with_capacity(24 * 1024 * 1024);
    DeflateDecoder::new(PAYLOAD_DEFLATE).read_to_end(&mut bytes).map_err(|e| format!("GuguClient.exe: {e}"))?;
    if bytes.is_empty() {
        return Err("GuguClient.exe is missing from this setup.".into());
    }

    report(15, s.stopping);
    stop_client(options.wait_for_exit.then_some(EXIT_GRACE));

    report(40, s.copying);
    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let client_exe = dir.join("GuguClient.exe");
    let uninstaller = dir.join("Uninstall.exe");
    replace_file(&client_exe, &bytes)?;
    if let Ok(own) = std::env::current_exe() {
        if own != uninstaller {
            let _ = fs::copy(&own, &uninstaller);
        }
    }

    report(75, s.shortcuts);
    if let Some((desktop, start_menu)) = options.shortcuts {
        sync_shortcut(desktop_shortcut_path(), desktop, &client_exe)?;
        sync_shortcut(start_menu_shortcut_path(), start_menu, &client_exe)?;
    }

    report(90, s.finishing);
    register_uninstall_entry(&dir, &client_exe, &uninstaller, bytes.len());
    report(100, s.finishing);
    Ok(())
}

pub fn perform_uninstall<F: Fn(i32, &str)>(
    remove_user_data: bool,
    s: &Strings,
    report: F,
) -> Result<(), String> {
    report(20, s.stopping);
    stop_client(None);

    report(55, s.deleting);
    let dir = install_dir();
    let client_exe = dir.join("GuguClient.exe");
    if client_exe.exists() {
        fs::remove_file(&client_exe).map_err(|e| format!("{}: {e}", client_exe.display()))?;
    }
    if let Some(p) = desktop_shortcut_path() {
        let _ = fs::remove_file(p);
    }
    if let Some(p) = start_menu_shortcut_path() {
        let _ = fs::remove_file(p);
    }
    remove_uninstall_entry();

    if remove_user_data {
        if let Some(d) = data_dir() {
            let _ = fs::remove_dir_all(d);
        }
    }

    report(100, s.deleting);
    Ok(())
}

/// Removes the install folder once this process is gone: `Uninstall.exe` runs
/// from inside it and cannot delete itself.
pub fn remove_folder_after_exit() {
    let dir = install_dir();
    let script = format!("ping 127.0.0.1 -n 3 >nul & rmdir /S /Q \"{0}\" & ping 127.0.0.1 -n 3 >nul & rmdir /S /Q \"{0}\"", dir.display());
    // `raw_arg`: cmd.exe does not understand Rust's quote escaping.
    let _ = Command::new("cmd.exe")
        .raw_arg(format!("/D /C {script}"))
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
