//! Open Roblox clients: uptime, memory, window tiling and the window titles
//! that stream mode hides.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::services::launch;
use crate::services::roblox_layout::{kill_pid, matches_process_name, platform_config, process_list};
use crate::state::AppState;

const TITLE_INTERVAL: Duration = Duration::from_secs(2);
/// Roblox needs a moment to create its window after the process starts.
const AUTO_TILE_DELAY: Duration = Duration::from_secs(8);

fn player_pids() -> Vec<u32> {
    let name = platform_config("player").process_name;
    process_list().into_iter().filter(|p| matches_process_name(&p.name, name)).map(|p| p.pid).collect()
}

pub fn list(state: &AppState) -> Vec<Value> {
    player_pids()
        .into_iter()
        .map(|pid| {
            let instance = state.launch.instance_id_for_pid(pid);
            let name = instance.as_deref().and_then(|id| state.running.info(id)).map(|(name, _)| name);
            let place = instance.as_deref().and_then(|id| crate::services::activity::current_place(state, id)).map(|(place, _)| place);
            let (memory, started) = win::process_info(pid).unwrap_or_default();
            json!({ "pid": pid, "instanceId": instance, "name": name, "placeId": place, "memoryBytes": memory, "startedAtMs": started })
        })
        .collect()
}

/// Closes one client. The pid is checked again so a stale row cannot hit
/// another program.
pub fn close(state: &AppState, pid: u32) -> bool {
    if let Some(id) = state.launch.instance_id_for_pid(pid) {
        return launch::kill_instance(state, &id);
    }
    player_pids().contains(&pid) && kill_pid(pid).unwrap_or(false)
}

/// Columns × rows for `count` windows, wider than tall.
fn grid(count: usize) -> (usize, usize) {
    let columns = (1..).find(|c| c * c >= count).unwrap_or(1);
    (columns, count.div_ceil(columns))
}

/// Arranges every client in a grid on the main monitor; returns how many.
pub fn tile() -> usize {
    let windows = win::client_windows(&player_pids());
    if windows.is_empty() {
        return 0;
    }
    let (columns, rows) = grid(windows.len());
    let (x, y, width, height) = win::work_area();
    let (cell_w, cell_h) = (width / columns as i32, height / rows as i32);
    for (i, window) in windows.iter().enumerate() {
        win::place(*window, x + (i % columns) as i32 * cell_w, y + (i / columns) as i32 * cell_h, cell_w, cell_h);
    }
    windows.len()
}

pub fn on_game_started(state: &Arc<AppState>) {
    if !state.settings.get_bool("auto-tile-windows") {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(AUTO_TILE_DELAY).await;
        if player_pids().len() > 1 {
            tile();
        }
    });
}

/// Stream mode: keeps the client's window title at plain "Roblox".
pub fn start_title_guard(state: &Arc<AppState>) {
    let weak = Arc::downgrade(state);
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(TITLE_INTERVAL).await;
            let Some(state) = weak.upgrade() else { return };
            if state.settings.get_bool("stream-mode") {
                let pids = state.launch.running_pids();
                if !pids.is_empty() {
                    win::client_windows(&pids).into_iter().for_each(win::hide_title);
                }
            }
        }
    });
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, FILETIME, HWND, LPARAM, RECT};
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SetWindowPos,
        SetWindowTextW, ShowWindowAsync, SystemParametersInfoW, SPI_GETWORKAREA, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER, SW_RESTORE,
    };

    /// Milliseconds between 1601-01-01 (FILETIME) and 1970-01-01.
    const FILETIME_EPOCH_MS: u64 = 11_644_473_600_000;

    /// `(working set bytes, start time in Unix ms)`.
    pub fn process_info(pid: u32) -> Option<(u64, u64)> {
        // SAFETY: the handle is checked and closed; every out-struct is sized
        // and lives across the calls.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut memory: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            memory.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let has_memory = K32GetProcessMemoryInfo(handle, &mut memory, memory.cb) != 0;
            let mut times: [FILETIME; 4] = std::mem::zeroed();
            let [created, exited, kernel, user] = &mut times;
            let has_times = GetProcessTimes(handle, created, exited, kernel, user) != 0;
            CloseHandle(handle);
            let ticks = (u64::from(times[0].dwHighDateTime) << 32) | u64::from(times[0].dwLowDateTime);
            let started = if has_times { (ticks / 10_000).saturating_sub(FILETIME_EPOCH_MS) } else { 0 };
            Some((if has_memory { memory.WorkingSetSize as u64 } else { 0 }, started))
        }
    }

    struct Search<'a> {
        pids: &'a [u32],
        found: Vec<HWND>,
    }

    fn title(window: HWND) -> String {
        let mut buffer = [0u16; 256];
        // SAFETY: the length passed is the buffer's.
        let len = unsafe { GetWindowTextW(window, buffer.as_mut_ptr(), buffer.len() as i32) };
        String::from_utf16_lossy(&buffer[..len.max(0) as usize])
    }

    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> BOOL {
        let search = &mut *(data as *mut Search);
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if search.pids.contains(&pid) && IsWindowVisible(window) != 0 && GetWindowTextLengthW(window) > 0 {
            let mut class = [0u16; 64];
            let len = GetClassNameW(window, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
            let class = String::from_utf16_lossy(&class[..len]).to_uppercase();
            if class.starts_with("WINDOWSCLIENT") || class == "ROBLOX" || title(window).starts_with("Roblox") {
                search.found.push(window);
            }
        }
        1
    }

    pub fn client_windows(pids: &[u32]) -> Vec<HWND> {
        let mut search = Search { pids, found: Vec::new() };
        // SAFETY: EnumWindows is synchronous, so `search` outlives the callback.
        unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
        search.found
    }

    pub fn work_area() -> (i32, i32, i32, i32) {
        let mut area = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        // SAFETY: SPI_GETWORKAREA writes one RECT.
        unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut RECT as *mut _, 0) };
        (area.left, area.top, area.right - area.left, area.bottom - area.top)
    }

    pub fn place(window: HWND, x: i32, y: i32, width: i32, height: i32) {
        // SAFETY: plain window calls; the async forms never block on a hung client.
        unsafe {
            ShowWindowAsync(window, SW_RESTORE);
            SetWindowPos(window, std::ptr::null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }

    pub fn hide_title(window: HWND) {
        const PLAIN: [u16; 7] = [b'R' as u16, b'o' as u16, b'b' as u16, b'l' as u16, b'o' as u16, b'x' as u16, 0];
        if title(window) != "Roblox" {
            // SAFETY: NUL-terminated constant.
            unsafe { SetWindowTextW(window, PLAIN.as_ptr()) };
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn process_info(_: u32) -> Option<(u64, u64)> {
        None
    }
    pub fn client_windows(_: &[u32]) -> Vec<usize> {
        Vec::new()
    }
    pub fn work_area() -> (i32, i32, i32, i32) {
        (0, 0, 1920, 1080)
    }
    pub fn place(_: usize, _: i32, _: i32, _: i32, _: i32) {}
    pub fn hide_title(_: usize) {}
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn reads_a_live_process() {
        let (memory, started) = super::win::process_info(std::process::id()).unwrap();
        assert!(memory > 1024 * 1024);
        assert!(crate::util::now_millis().abs_diff(started) < 600_000, "{started}");
        let (_, _, width, height) = super::win::work_area();
        assert!(width > 0 && height > 0);
        assert!(super::win::client_windows(&[]).is_empty());
    }

    #[test]
    fn grid_fits_every_window() {
        assert_eq!(super::grid(1), (1, 1));
        assert_eq!(super::grid(2), (2, 1));
        assert_eq!(super::grid(4), (2, 2));
        assert_eq!(super::grid(5), (3, 2));
        for n in 1..40 {
            let (c, r) = super::grid(n);
            assert!(c * r >= n);
        }
    }
}
