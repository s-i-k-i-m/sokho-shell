//! Safe wrappers over Windows Console, Process, Time, and System Info APIs.

use std::ffi::c_void;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
const STD_ERROR_HANDLE: u32 = (-12i32) as u32;

const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
const ENABLE_LINE_INPUT: u32 = 0x0002;
const ENABLE_ECHO_INPUT: u32 = 0x0004;
const ENABLE_WINDOW_INPUT: u32 = 0x0008;
const ENABLE_EXTENDED_FLAGS: u32 = 0x0080;
const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;

const KEY_EVENT: u16 = 0x0001;
const WINDOW_BUFFER_SIZE_EVENT: u16 = 0x0004;

const RIGHT_ALT_PRESSED: u32 = 0x0001;
const LEFT_ALT_PRESSED: u32 = 0x0002;
const RIGHT_CTRL_PRESSED: u32 = 0x0004;
const LEFT_CTRL_PRESSED: u32 = 0x0008;
const SHIFT_PRESSED: u32 = 0x0010;

const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_ESCAPE: u16 = 0x1B;
const VK_END: u16 = 0x23;
const VK_HOME: u16 = 0x24;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_DELETE: u16 = 0x2E;

const CTRL_C_EVENT: u32 = 0;
const INVALID_FILE_ATTRIBUTES: u32 = u32::MAX;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;

const HKEY_CURRENT_USER: isize = -2147483647isize; // 0x80000001
const HKEY_LOCAL_MACHINE: isize = -2147483646isize; // 0x80000002
const KEY_READ: u32 = 0x20019;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct Coord {
    x: i16,
    y: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SmallRect {
    left: i16,
    top: i16,
    right: i16,
    bottom: i16,
}

#[repr(C)]
struct ConsoleScreenBufferInfo {
    dw_size: Coord,
    dw_cursor_position: Coord,
    w_attributes: u16,
    sr_window: SmallRect,
    dw_maximum_window_size: Coord,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeyEventRecord {
    b_key_down: i32,
    w_repeat_count: u16,
    w_virtual_key_code: u16,
    w_virtual_scan_code: u16,
    u_char: u16,
    dw_control_key_state: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
union InputEventUnion {
    key_event: KeyEventRecord,
    _pad: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct InputRecord {
    event_type: u16,
    _reserved: u16,
    event: InputEventUnion,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FileTime {
    dw_low_date_time: u32,
    dw_high_date_time: u32,
}

#[repr(C)]
#[derive(Default)]
struct SystemTimeWin {
    w_year: u16,
    w_month: u16,
    w_day_of_week: u16,
    w_day: u16,
    w_hour: u16,
    w_minute: u16,
    w_second: u16,
    w_milliseconds: u16,
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

#[repr(C)]
struct OsVersionInfoW {
    dw_os_version_info_size: u32,
    dw_major_version: u32,
    dw_minor_version: u32,
    dw_build_number: u32,
    dw_platform_id: u32,
    sz_csd_version: [u16; 128],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(n_std_handle: u32) -> *mut c_void;
    fn GetConsoleMode(h_console_handle: *mut c_void, lp_mode: *mut u32) -> i32;
    fn SetConsoleMode(h_console_handle: *mut c_void, dw_mode: u32) -> i32;
    fn SetConsoleCP(w_code_page_id: u32) -> i32;
    fn SetConsoleOutputCP(w_code_page_id: u32) -> i32;
    fn ReadConsoleInputW(
        h_console_input: *mut c_void,
        lp_buffer: *mut InputRecord,
        n_length: u32,
        lp_number_of_events_read: *mut u32,
    ) -> i32;
    fn GetConsoleScreenBufferInfo(
        h_console_output: *mut c_void,
        lp_console_screen_buffer_info: *mut ConsoleScreenBufferInfo,
    ) -> i32;
    fn SetConsoleCtrlHandler(
        handler_routine: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
    fn GetTickCount64() -> u64;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    fn GetDiskFreeSpaceExW(
        lp_directory_name: *const u16,
        lp_free_bytes_available_to_caller: *mut u64,
        lp_total_number_of_bytes: *mut u64,
        lp_total_number_of_free_bytes: *mut u64,
    ) -> i32;
    fn GetSystemTimes(
        lp_idle_time: *mut FileTime,
        lp_kernel_time: *mut FileTime,
        lp_user_time: *mut FileTime,
    ) -> i32;
    fn GetLocalTime(lp_system_time: *mut SystemTimeWin);
    fn FileTimeToLocalFileTime(lp_file_time: *const FileTime, lp_local_file_time: *mut FileTime) -> i32;
    fn FileTimeToSystemTime(lp_file_time: *const FileTime, lp_system_time: *mut SystemTimeWin) -> i32;
    fn GetFileAttributesW(lp_file_name: *const u16) -> u32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        h_key: isize,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut isize,
    ) -> i32;
    fn RegEnumValueW(
        h_key: isize,
        dw_index: u32,
        lp_value_name: *mut u16,
        lpcch_value_name: *mut u32,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> i32;
    fn RegCloseKey(h_key: isize) -> i32;
}

#[link(name = "ntdll")]
extern "system" {
    fn RtlGetVersion(lp_version_information: *mut OsVersionInfoW) -> i32;
}

unsafe extern "system" fn ctrl_c_handler(ctrl_type: u32) -> i32 {
    // Keep Sokho Shell alive when Ctrl+C interrupts a child process.
    if ctrl_type == CTRL_C_EVENT {
        1
    } else {
        0
    }
}

/// Enable UTF-8 console code pages and VT ANSI escape sequence processing.
pub fn configure_console() {
    unsafe {
        SetConsoleCP(65001);
        SetConsoleOutputCP(65001);
        for id in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let handle = GetStdHandle(id);
            let mut mode = 0u32;
            if GetConsoleMode(handle, &mut mode) != 0 {
                SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
            }
        }
    }
}

/// Prevent Ctrl+C from terminating the shell itself while running child processes.
pub fn install_ctrl_c_guard() {
    unsafe {
        SetConsoleCtrlHandler(Some(ctrl_c_handler), 1);
    }
}

/// RAII guard that places stdin into raw key-event mode and restores original mode on drop.
pub struct RawInputGuard {
    handle: *mut c_void,
    orig_mode: u32,
    active: bool,
}

impl RawInputGuard {
    pub fn enter() -> io::Result<Self> {
        unsafe {
            let handle = GetStdHandle(STD_INPUT_HANDLE);
            let mut orig_mode = 0u32;
            if GetConsoleMode(handle, &mut orig_mode) == 0 {
                return Err(io::Error::last_os_error());
            }
            let raw_mode = (orig_mode
                & !(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT))
                | ENABLE_WINDOW_INPUT
                | ENABLE_EXTENDED_FLAGS;
            if SetConsoleMode(handle, raw_mode) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                handle,
                orig_mode,
                active: true,
            })
        }
    }
}

impl Drop for RawInputGuard {
    fn drop(&mut self) {
        if self.active {
            unsafe {
                SetConsoleMode(self.handle, self.orig_mode);
            }
        }
    }
}

/// Decoded console key/resize input events for the interactive line editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEvent {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Tab,
    ShiftTab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    CtrlLeft,
    CtrlRight,
    AltUp,
    Ctrl(char),
    Esc,
    Resize,
}

/// Read the next meaningful key or resize event from Windows console input.
pub fn read_key_event() -> io::Result<KeyEvent> {
    let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    let mut high_surrogate: Option<u16> = None;

    loop {
        let mut rec = InputRecord {
            event_type: 0,
            _reserved: 0,
            event: InputEventUnion { _pad: [0; 4] },
        };
        let mut read_count = 0u32;
        let ok = unsafe { ReadConsoleInputW(handle, &mut rec, 1, &mut read_count) };
        if ok == 0 || read_count == 0 {
            return Err(io::Error::last_os_error());
        }

        if rec.event_type == WINDOW_BUFFER_SIZE_EVENT {
            return Ok(KeyEvent::Resize);
        }
        if rec.event_type != KEY_EVENT {
            continue;
        }

        let ke = unsafe { rec.event.key_event };
        if ke.b_key_down == 0 {
            continue;
        }

        let ctrl = (ke.dw_control_key_state & (LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED)) != 0;
        let alt = (ke.dw_control_key_state & (LEFT_ALT_PRESSED | RIGHT_ALT_PRESSED)) != 0;
        let shift = (ke.dw_control_key_state & SHIFT_PRESSED) != 0;
        let alt_gr = (ke.dw_control_key_state & LEFT_CTRL_PRESSED) != 0
            && (ke.dw_control_key_state & RIGHT_ALT_PRESSED) != 0;

        match ke.w_virtual_key_code {
            VK_RETURN => return Ok(KeyEvent::Enter),
            VK_BACK => return Ok(KeyEvent::Backspace),
            VK_DELETE => return Ok(KeyEvent::Delete),
            VK_TAB => return Ok(if shift { KeyEvent::ShiftTab } else { KeyEvent::Tab }),
            VK_ESCAPE => return Ok(KeyEvent::Esc),
            VK_HOME => return Ok(KeyEvent::Home),
            VK_END => return Ok(KeyEvent::End),
            VK_LEFT => return Ok(if ctrl { KeyEvent::CtrlLeft } else { KeyEvent::Left }),
            VK_RIGHT => return Ok(if ctrl { KeyEvent::CtrlRight } else { KeyEvent::Right }),
            VK_UP => return Ok(if alt { KeyEvent::AltUp } else { KeyEvent::Up }),
            VK_DOWN => return Ok(KeyEvent::Down),
            _ => {}
        }

        let code_unit = ke.u_char;
        if code_unit == 0 {
            continue;
        }

        // Ctrl+A..Ctrl+Z produce control codes 1..26 unless AltGr is held.
        if ctrl && !alt_gr && (1..=26).contains(&code_unit) {
            let letter = ((code_unit as u8 - 1) + b'a') as char;
            return Ok(KeyEvent::Ctrl(letter));
        }

        // Handle UTF-16 surrogate pairs for emoji / supplementary Unicode chars.
        if (0xD800..=0xDBFF).contains(&code_unit) {
            high_surrogate = Some(code_unit);
            continue;
        }
        if let Some(hi) = high_surrogate.take() {
            if (0xDC00..=0xDFFF).contains(&code_unit) {
                let cp = 0x10000 + (((hi as u32 - 0xD800) << 10) | (code_unit as u32 - 0xDC00));
                if let Some(ch) = char::from_u32(cp) {
                    return Ok(KeyEvent::Char(ch));
                }
            }
        }

        if let Some(ch) = char::from_u32(code_unit as u32) {
            if !ch.is_control() {
                return Ok(KeyEvent::Char(ch));
            }
        }
    }
}

/// Return current console window dimensions `(columns, rows)`.
pub fn console_size() -> (u16, u16) {
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut info = std::mem::zeroed::<ConsoleScreenBufferInfo>();
        if GetConsoleScreenBufferInfo(handle, &mut info) != 0 {
            let cols = (info.sr_window.right - info.sr_window.left + 1).max(20) as u16;
            let rows = (info.sr_window.bottom - info.sr_window.top + 1).max(5) as u16;
            return (cols, rows);
        }
    }
    (100, 30)
}

/// Current local wall-clock time as `HH:MM`.
pub fn local_time_hm() -> String {
    let mut st = SystemTimeWin::default();
    unsafe { GetLocalTime(&mut st) };
    format!("{:02}:{:02}", st.w_hour, st.w_minute)
}

/// Format a `SystemTime` into local `YYYY-MM-DD HH:MM`.
pub fn format_system_time(st: SystemTime) -> String {
    let Ok(dur) = st.duration_since(UNIX_EPOCH) else {
        return "1970-01-01 00:00".to_string();
    };
    // Windows FILETIME epoch starts 11644473600 seconds before UNIX_EPOCH, in 100ns ticks.
    let ticks = (dur.as_secs() + 11_644_473_600) * 10_000_000 + (dur.subsec_nanos() as u64 / 100);
    let ft = FileTime {
        dw_low_date_time: ticks as u32,
        dw_high_date_time: (ticks >> 32) as u32,
    };
    let mut local_ft = FileTime {
        dw_low_date_time: 0,
        dw_high_date_time: 0,
    };
    let mut sys = SystemTimeWin::default();
    unsafe {
        if FileTimeToLocalFileTime(&ft, &mut local_ft) != 0
            && FileTimeToSystemTime(&local_ft, &mut sys) != 0
        {
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                sys.w_year, sys.w_month, sys.w_day, sys.w_hour, sys.w_minute
            );
        }
    }
    "????-??-?? ??:??".to_string()
}

pub fn uptime_hm() -> (u64, u64) {
    let total_mins = unsafe { GetTickCount64() } / 60_000;
    (total_mins / 60, total_mins % 60)
}

pub fn memory_info() -> (f64, f64, u32) {
    let mut ms = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut ms) != 0 && ms.ull_total_phys > 0 {
            let gb = 1024.0 * 1024.0 * 1024.0;
            let total = ms.ull_total_phys as f64 / gb;
            let used = ms.ull_total_phys.saturating_sub(ms.ull_avail_phys) as f64 / gb;
            return (used, total, ms.dw_memory_load);
        }
    }
    (0.0, 0.0, 0)
}

pub fn disk_info(path: &Path) -> (f64, f64, u32) {
    let root = path
        .components()
        .next()
        .map(|c| format!("{}\\", c.as_os_str().to_string_lossy().trim_end_matches('\\')))
        .unwrap_or_else(|| "C:\\".to_string());
    let mut wide: Vec<u16> = root.encode_utf16().collect();
    wide.push(0);
    let mut free_avail = 0u64;
    let mut total = 0u64;
    let mut free_total = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(wide.as_ptr(), &mut free_avail, &mut total, &mut free_total) != 0
            && total > 0
        {
            let gb = 1024.0 * 1024.0 * 1024.0;
            let used = total.saturating_sub(free_total);
            let pct = ((used as f64 / total as f64) * 100.0).round() as u32;
            return (used as f64 / gb, total as f64 / gb, pct);
        }
    }
    (0.0, 0.0, 0)
}

fn ft_to_u64(ft: FileTime) -> u64 {
    ((ft.dw_high_date_time as u64) << 32) | (ft.dw_low_date_time as u64)
}

pub fn cpu_load_percent() -> u32 {
    let mut idle1 = FileTime { dw_low_date_time: 0, dw_high_date_time: 0 };
    let mut kern1 = FileTime { dw_low_date_time: 0, dw_high_date_time: 0 };
    let mut user1 = FileTime { dw_low_date_time: 0, dw_high_date_time: 0 };
    let mut idle2 = FileTime { dw_low_date_time: 0, dw_high_date_time: 0 };
    let mut kern2 = FileTime { dw_low_date_time: 0, dw_high_date_time: 0 };
    let mut user2 = FileTime { dw_low_date_time: 0, dw_high_date_time: 0 };

    unsafe {
        if GetSystemTimes(&mut idle1, &mut kern1, &mut user1) == 0 {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(50));
        if GetSystemTimes(&mut idle2, &mut kern2, &mut user2) == 0 {
            return 0;
        }
    }

    let idle_d = ft_to_u64(idle2).saturating_sub(ft_to_u64(idle1));
    let total_d = (ft_to_u64(kern2).saturating_sub(ft_to_u64(kern1)))
        + (ft_to_u64(user2).saturating_sub(ft_to_u64(user1)));
    if total_d == 0 {
        return 0;
    }
    (((total_d.saturating_sub(idle_d)) as f64 / total_d as f64) * 100.0).round() as u32
}

pub fn windows_version_string() -> String {
    let mut info = OsVersionInfoW {
        dw_os_version_info_size: std::mem::size_of::<OsVersionInfoW>() as u32,
        dw_major_version: 0,
        dw_minor_version: 0,
        dw_build_number: 0,
        dw_platform_id: 0,
        sz_csd_version: [0; 128],
    };
    unsafe {
        if RtlGetVersion(&mut info) == 0 {
            let edition = if info.dw_major_version == 10 && info.dw_build_number >= 22000 {
                "Windows 11"
            } else {
                "Windows"
            };
            return format!(
                "{} ({}.{}.{})",
                edition, info.dw_major_version, info.dw_minor_version, info.dw_build_number
            );
        }
    }
    "Windows (x64)".to_string()
}

/// Check if `path` exists as a regular file or Windows App Execution Alias reparse point.
pub fn path_exists_as_file(path: &Path) -> bool {
    if path.is_file() {
        return true;
    }
    let mut wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().collect();
    wide.push(0);
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_DIRECTORY) == 0
}

fn read_reg_env_key(root: isize, subkey: &str) -> Vec<(String, String)> {
    let mut sub_wide: Vec<u16> = subkey.encode_utf16().collect();
    sub_wide.push(0);
    let mut hkey: isize = 0;
    if unsafe { RegOpenKeyExW(root, sub_wide.as_ptr(), 0, KEY_READ, &mut hkey) } != 0 {
        return Vec::new();
    }

    let mut pairs = Vec::new();
    let mut idx = 0u32;
    loop {
        let mut name_buf = vec![0u16; 512];
        let mut name_len = name_buf.len() as u32;
        let mut val_type = 0u32;
        let mut data_buf = vec![0u8; 32768];
        let mut data_len = data_buf.len() as u32;

        let rc = unsafe {
            RegEnumValueW(
                hkey,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                &mut val_type,
                data_buf.as_mut_ptr(),
                &mut data_len,
            )
        };
        if rc != 0 {
            break;
        }
        idx += 1;

        if val_type == REG_SZ || val_type == REG_EXPAND_SZ {
            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let u16_len = (data_len as usize) / 2;
            let words: Vec<u16> = data_buf[..u16_len * 2]
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&w| w != 0)
                .collect();
            let val = String::from_utf16_lossy(&words);
            pairs.push((name, val));
        }
    }

    unsafe { RegCloseKey(hkey) };
    pairs
}

/// Read current Machine and User environment variables from the Windows Registry.
///
/// Returns `(merged_vars, merged_path)` with Machine PATH followed by User PATH.
pub fn read_registry_env() -> (Vec<(String, String)>, Option<String>) {
    let sys_vars = read_reg_env_key(
        HKEY_LOCAL_MACHINE,
        r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
    );
    let user_vars = read_reg_env_key(HKEY_CURRENT_USER, "Environment");

    let mut sys_path = String::new();
    let mut user_path = String::new();
    let mut merged = Vec::new();

    for (k, v) in sys_vars {
        if k.eq_ignore_ascii_case("PATH") {
            sys_path = v;
        } else {
            merged.push((k, v));
        }
    }
    for (k, v) in user_vars {
        if k.eq_ignore_ascii_case("PATH") {
            user_path = v;
        } else {
            merged.push((k, v));
        }
    }

    let combined_path = match (sys_path.is_empty(), user_path.is_empty()) {
        (true, true) => None,
        (false, true) => Some(sys_path),
        (true, false) => Some(user_path),
        (false, false) => Some(format!("{};{}", sys_path.trim_end_matches(';'), user_path)),
    };
    (merged, combined_path)
}
