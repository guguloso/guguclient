#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Gugu Client setup: installs, updates and removes the launcher.
//!
//! `--update`      update without questions and reopen the launcher (auto-update)
//! `--uninstall`   open on the uninstall screen (also when named `Uninstall.exe`)
//! `--silent`      no window

mod logo;
mod strings;
mod ui;

#[cfg(windows)]
mod install;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let named_uninstall = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        .is_some_and(|n| n.contains("uninstall"));
    let update = has("--update");
    let uninstall = !update && (named_uninstall || has("--uninstall"));
    let s = strings::strings(install::detect_language());

    if has("--silent") {
        let result = if uninstall {
            install::perform_uninstall(false, s, |_, _| {}).map(|()| install::remove_folder_after_exit())
        } else {
            let options = if update { install::Options::update() } else { install::Options { shortcuts: Some((true, true)), wait_for_exit: false } };
            install::perform_install(options, s, |_, _| {})
        };
        std::process::exit(i32::from(result.is_err()));
    }
    window::run(s, uninstall, update);
}

#[cfg(not(windows))]
fn main() {
    eprintln!("The setup only runs on Windows.");
}
