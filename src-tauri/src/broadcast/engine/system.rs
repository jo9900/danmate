//! What is running on this computer: programs, windows and screens.

use std::collections::HashMap;

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClientRect, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible,
    WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, HSTRING, PWSTR, w};

#[derive(Clone, Debug, PartialEq)]
pub struct AppWindow {
    /// The window handle as a number, so it can move between threads.
    pub handle: isize,
    pub title: String,
    pub process_id: u32,
    pub program: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// The monitor handle as a number.
    pub handle: isize,
    /// Windows' own name, for example `\\\\.\\DISPLAY1`.
    pub name: String,
    pub width: i32,
    pub height: i32,
}

struct Process {
    parent: u32,
    program: String,
}

/// A snapshot of all running processes.
pub struct Processes(HashMap<u32, Process>);

impl Processes {
    pub fn snapshot() -> Self {
        let mut processes = HashMap::new();
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return Self(processes);
            };
            let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut found = Process32FirstW(snapshot, &mut entry).is_ok();
            while found {
                let program = from_wide(&entry.szExeFile);
                processes.insert(entry.th32ProcessID, Process { parent: entry.th32ParentProcessID, program });
                found = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
        }
        Self(processes)
    }

    pub fn program(&self, id: u32) -> Option<&str> {
        self.0.get(&id).map(|process| process.program.as_str())
    }

    /// The topmost ancestor that is the same program. Capturing it covers its helpers.
    pub fn root_of(&self, id: u32) -> u32 {
        let mut root = id;
        // The limit guards against ids that Windows reused into a loop.
        for _ in 0..16 {
            let Some(process) = self.0.get(&root) else { return root };
            let parent = process.parent;
            if parent == root || !self.program(parent).is_some_and(|name| name.eq_ignore_ascii_case(&process.program)) {
                return root;
            }
            root = parent;
        }
        root
    }

    /// Top processes of every running copy of `program`.
    pub fn roots_named(&self, program: &str) -> Vec<u32> {
        let mut roots: Vec<u32> = self
            .0
            .iter()
            .filter(|(_, process)| process.program.eq_ignore_ascii_case(program))
            .map(|(&id, _)| self.root_of(id))
            .collect();
        roots.sort_unstable();
        roots.dedup();
        roots
    }
}

fn from_wide(text: &[u16]) -> String {
    let end = text.iter().position(|&unit| unit == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// Windows a person could pick, without this program's own.
pub fn app_windows(processes: &Processes) -> Vec<AppWindow> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
        list.push(window);
        true.into()
    }
    let mut handles: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&raw mut handles as isize));
    }
    let mut windows: Vec<AppWindow> = handles.into_iter().filter_map(|window| describe(window, processes)).collect();
    windows.sort_by_key(|window| window.title.to_lowercase());
    windows
}

fn describe(window: HWND, processes: &Processes) -> Option<AppWindow> {
    unsafe {
        if !IsWindowVisible(window).as_bool() || GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 {
            return None;
        }
        let mut cloaked = 0_u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        let mut area = RECT::default();
        let has_area = GetClientRect(window, &mut area).is_ok();
        let mut title = [0_u16; 256];
        let length = GetWindowTextW(window, &mut title) as usize;
        let mut process_id = 0;
        GetWindowThreadProcessId(window, Some(&mut process_id));
        if cloaked != 0 || !has_area || length == 0 || process_id == std::process::id() {
            return None;
        }
        Some(AppWindow {
            handle: window.0 as isize,
            title: String::from_utf16_lossy(&title[..length]),
            process_id,
            program: processes.program(process_id).unwrap_or_default().to_owned(),
        })
    }
}

pub fn screens() -> Vec<Screen> {
    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<Screen>) };
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast()) }.as_bool() {
            let area = info.monitorInfo.rcMonitor;
            list.push(Screen {
                handle: monitor.0 as isize,
                name: from_wide(&info.szDevice),
                width: area.right - area.left,
                height: area.bottom - area.top,
            });
        }
        true.into()
    }
    let mut screens: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(&raw mut screens as isize));
    }
    screens
}

pub fn exists(window: isize) -> bool {
    unsafe { IsWindow(Some(HWND(window as *mut _))) }.as_bool()
}

pub fn is_minimized(window: isize) -> bool {
    unsafe { IsIconic(HWND(window as *mut _)) }.as_bool()
}

/// The name a program gives itself, for example "Google Chrome" for chrome.exe.
pub fn program_label(process_id: u32) -> Option<String> {
    let mut path = [0_u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_id).ok()?;
        let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        found.ok()?;
        let path = HSTRING::from_wide(&path[..length as usize]);
        let mut facts = vec![0_u8; GetFileVersionInfoSizeW(&path, None) as usize];
        GetFileVersionInfoW(&path, None, facts.len() as u32, facts.as_mut_ptr().cast()).ok()?;

        let (mut value, mut size) = (std::ptr::null_mut(), 0);
        let translation = w!("\\VarFileInfo\\Translation");
        if !VerQueryValueW(facts.as_ptr().cast(), translation, &mut value, &mut size).as_bool() || size < 4 {
            return None;
        }
        let [language, code_page] = value.cast::<[u16; 2]>().read_unaligned();
        let key = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\FileDescription"));
        if !VerQueryValueW(facts.as_ptr().cast(), &key, &mut value, &mut size).as_bool() {
            return None;
        }
        let label = from_wide(std::slice::from_raw_parts(value.cast(), size as usize)).trim().to_owned();
        (!label.is_empty()).then_some(label)
    }
}
