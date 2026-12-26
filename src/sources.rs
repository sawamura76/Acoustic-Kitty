//! Discover prospective recording targets without opening any capture streams.
use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use std::{collections::HashMap, ffi::c_void, ptr};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, S_OK},
        Graphics::{Dwm::*, Gdi::*},
        Media::Audio::*,
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::{Com::*, Diagnostics::ToolHelp::*, Threading::*},
        UI::{Shell::ExtractIconExW, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, Interface, Owned, PWSTR, w},
};

#[derive(serde::Serialize)]
pub struct Source {
    pub pid: u32,
    pub name: String,
    pub title: String,
    pub active: bool,
    pub icon: Option<String>,
}

struct Process {
    parent: u32,
    exe: String,
}

type Processes = HashMap<u32, Process>;
type Titles = HashMap<u32, String>;

fn snapshot() -> Result<Processes> {
    let mut processes = Processes::new();
    unsafe {
        let snap = Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        let mut row = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        Process32FirstW(*snap, &mut row)?;
        loop {
            let size = row
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(row.szExeFile.len());
            processes.insert(
                row.th32ProcessID,
                Process {
                    parent: row.th32ParentProcessID,
                    exe: String::from_utf16_lossy(&row.szExeFile[..size]),
                },
            );
            if Process32NextW(*snap, &mut row).is_err() {
                break;
            }
        }
    }
    Ok(processes)
}

fn owner(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

fn has_class(window: HWND, name: &str) -> bool {
    let mut buf = [0u16; 80];
    let len = unsafe { GetClassNameW(window, &mut buf) } as usize;
    buf[..len].iter().copied().eq(name.encode_utf16())
}

// An older Store app's top-level frame belongs to ApplicationFrameHost.
// Its CoreWindow child identifies the actual process producing the audio.
unsafe extern "system" fn visit_frame_child(window: HWND, data: LPARAM) -> BOOL {
    if has_class(window, "Windows.UI.Core.CoreWindow") {
        unsafe { *(data.0 as *mut u32) = owner(window) };
        return BOOL(0);
    }
    BOOL(1)
}

// EnumWindows calls this synchronously, in Z order. Keep the front window's
// caption for each process. The PID, not the caption, identifies a recording.
unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> BOOL {
    unsafe {
        let mut pid = owner(window);
        let titles = &mut *(data.0 as *mut Titles);
        if pid == 0
            || pid == std::process::id()
            || titles.contains_key(&pid)
            || !IsWindowVisible(window).as_bool()
        {
            return BOOL(1);
        }
        let style = GetWindowLongW(window, GWL_EXSTYLE) as u32;
        if style & WS_EX_APPWINDOW.0 == 0 && style & (WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0) != 0
        {
            return BOOL(1);
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, ptr::from_mut(&mut cloaked).cast(), 4);
        if cloaked == 0 {
            if has_class(window, "ApplicationFrameWindow") {
                pid = 0;
                let _ = EnumChildWindows(
                    Some(window),
                    Some(visit_frame_child),
                    LPARAM(ptr::from_mut(&mut pid) as isize),
                );
                if pid == 0 || titles.contains_key(&pid) {
                    return BOOL(1);
                }
            }
            let mut chars = [0u16; 512];
            let len = GetWindowTextW(window, &mut chars);
            if len > 0 {
                let title = String::from_utf16_lossy(&chars[..len as usize]);
                if !title.trim().is_empty() {
                    titles.insert(pid, title);
                }
            }
        }
    }
    BOOL(1)
}

fn sessions() -> windows::core::Result<HashMap<u32, bool>> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    let mut found = HashMap::new();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _apartment = Apartment;
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let endpoints = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for index in 0..endpoints.GetCount()? {
            // A USB or Bluetooth device may disappear during enumeration.
            let Ok(sessions) = endpoints
                .Item(index)
                .and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|m| m.GetSessionEnumerator())
            else {
                continue;
            };
            for i in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions
                    .GetSession(i)
                    .and_then(|s| s.cast::<IAudioSessionControl2>())
                else {
                    continue;
                };
                let (Ok(pid), Ok(state)) = (session.GetProcessId(), session.GetState()) else {
                    continue;
                };
                if pid != 0
                    && state != AudioSessionStateExpired
                    && session.IsSystemSoundsSession() != S_OK
                {
                    *found.entry(pid).or_insert(false) |= state == AudioSessionStateActive;
                }
            }
        }
    }
    Ok(found)
}

fn target(pid: u32, processes: &Processes, titles: &Titles, me: u32, shell: u32) -> Option<u32> {
    // Chromium and other multiprocess apps can restart their audio process.
    // Prefer the window owner to keep the recording alive across restarts.
    // Stop at an unrelated executable, e.g. a game launched from a store.
    let mut at = pid;
    let mut target = pid;
    let mut grouping = true;
    // A parent may have exited and its PID been recycled. Bound the walk.
    for _ in 0..32 {
        if at == me {
            return None;
        }
        if at == 0 || at == shell {
            break;
        }
        let Some(proc) = processes.get(&at) else {
            break;
        };
        if grouping {
            target = at;
            let child = proc.exe.to_ascii_lowercase();
            grouping = !titles.contains_key(&at)
                && processes.get(&proc.parent).is_some_and(|parent| {
                    parent.exe.eq_ignore_ascii_case(&child)
                        || child == "msedgewebview2.exe"
                        || child.ends_with("helper.exe")
                });
        }
        at = proc.parent;
    }
    (target != 0 && target != shell && processes.contains_key(&target)).then_some(target)
}

/// Called on a worker. No device or inactive audio service should prevent a
/// user from choosing an app before it starts playing.
pub fn list() -> Result<Vec<Source>> {
    let processes = snapshot()?;
    let mut titles = Titles::new();
    let shell = unsafe {
        EnumWindows(Some(visit), LPARAM(ptr::from_mut(&mut titles) as isize))?;
        // Explorer owns most apps launched from the desktop. Targeting its
        // process tree could include audio from many unrelated applications.
        owner(GetShellWindow())
    };
    let mut targets = HashMap::<u32, bool>::new();
    for (pid, active) in titles
        .keys()
        .map(|&pid| (pid, false))
        .chain(sessions().unwrap_or_default())
    {
        if let Some(root) = target(pid, &processes, &titles, std::process::id(), shell) {
            *targets.entry(root).or_default() |= active;
        }
    }
    let mut out = Vec::new();
    for (pid, active) in targets {
        let exe = &processes[&pid].exe;
        let path = executable(pid);
        let name = path.as_ref().and_then(description).unwrap_or_else(|| {
            exe.strip_suffix(".exe")
                .or_else(|| exe.strip_suffix(".EXE"))
                .unwrap_or(exe)
                .to_owned()
        });
        out.push(Source {
            pid,
            name,
            title: titles.remove(&pid).unwrap_or_default(),
            active,
            icon: path.as_ref().and_then(icon),
        });
    }
    out.sort_by_cached_key(|a| (!a.active, a.name.to_lowercase(), a.pid));
    Ok(out)
}

fn executable(pid: u32) -> Option<HSTRING> {
    unsafe {
        let handle = Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let mut buf = vec![0u16; 32768];
        let mut len = buf.len() as u32;
        QueryFullProcessImageNameW(
            *handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .ok()?;
        let path = HSTRING::from_wide(&buf[..len as usize]);
        // Avoid network access for metadata when an app runs from a share.
        (!path.starts_with(&[b'\\' as u16; 2])).then_some(path)
    }
}

fn description(path: &HSTRING) -> Option<String> {
    unsafe {
        let size = GetFileVersionInfoSizeW(path, None);
        if size == 0 || size > 4_194_304 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let block = buf.as_mut_ptr().cast::<c_void>();
        GetFileVersionInfoW(path, None, size, block).ok()?;
        let mut value = ptr::null_mut();
        let mut len = 0;
        if !VerQueryValueW(
            block,
            w!("\\VarFileInfo\\Translation"),
            &mut value,
            &mut len,
        )
        .as_bool()
            || len < 4
            || value.is_null()
        {
            return None;
        }
        let start = (value as usize).checked_sub(block as usize)?;
        let pair = buf.get(start..start.checked_add(4)?)?;
        let lang = u16::from_le_bytes([pair[0], pair[1]]);
        let code = u16::from_le_bytes([pair[2], pair[3]]);
        let key = HSTRING::from(format!(
            "\\StringFileInfo\\{lang:04x}{code:04x}\\FileDescription"
        ));
        if !VerQueryValueW(block, &key, &mut value, &mut len).as_bool()
            || len == 0
            || value.is_null()
        {
            return None;
        }
        let start = (value as usize).checked_sub(block as usize)?;
        let bytes = buf.get(start..start.checked_add(2 * len.min(256) as usize)?)?;
        let chars: Vec<_> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes)
            .collect();
        let name = String::from_utf16_lossy(&chars)
            .trim_end_matches('\0')
            .trim()
            .to_owned();
        (!name.is_empty()).then_some(name)
    }
}

fn icon(path: &HSTRING) -> Option<String> {
    const SIDE: i32 = 32;
    const BYTES: usize = (SIDE * SIDE * 4) as usize;
    let mut pixels = [0u8; BYTES];
    unsafe {
        let mut handle = HICON::default();
        if ExtractIconExW(path, 0, Some(&mut handle), None, 1) != 1 || handle.is_invalid() {
            return None;
        }
        let handle = Owned::new(handle);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIDE,
                biHeight: -SIDE,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = ptr::null_mut();
        let bitmap =
            Owned::new(CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?);
        if bits.is_null() {
            return None;
        }
        ptr::write_bytes(bits.cast::<u8>(), 0, BYTES);
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let saved = SelectObject(dc, (*bitmap).into());
        let drawn = !saved.is_invalid()
            && DrawIconEx(dc, 0, 0, *handle, SIDE, SIDE, 0, None, DI_NORMAL).is_ok();
        if !saved.is_invalid() {
            let _ = SelectObject(dc, saved);
        }
        let _ = GdiFlush();
        let _ = DeleteDC(dc);
        if !drawn {
            return None;
        }
        ptr::copy_nonoverlapping(bits.cast::<u8>(), pixels.as_mut_ptr(), BYTES);
    }
    // Win32 draws premultiplied BGRA. PNG uses straight alpha and RGB order.
    if pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        return None;
    }
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        let alpha = px[3] as u16;
        if alpha != 0 && alpha != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u16 * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(&pixels, SIDE as u32, SIDE as u32, ExtendedColorType::Rgba8)
        .ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_is_the_app_not_its_launcher_or_another_copy() {
        let processes = [
            (1, 0, "explorer.exe"),
            (2, 1, "launcher.exe"),
            (3, 2, "browser.exe"),
            (4, 3, "browser.exe"),
            (5, 4, "browser.exe"),
            (6, 3, "browser.exe"),
            (7, 2, "other.exe"),
            (8, 7, "msedgewebview2.exe"),
            (9, 8, "msedgewebview2.exe"),
        ]
        .into_iter()
        .map(|(pid, parent, exe)| {
            (
                pid,
                Process {
                    parent,
                    exe: exe.into(),
                },
            )
        })
        .collect();
        let titles = [2, 3, 6, 7]
            .into_iter()
            .map(|pid| (pid, String::from("Window")))
            .collect();
        assert_eq!(target(5, &processes, &titles, 20, 1), Some(3));
        assert_eq!(target(6, &processes, &titles, 20, 1), Some(6));
        assert_eq!(target(9, &processes, &titles, 20, 1), Some(7));
        assert_eq!(target(9, &processes, &titles, 7, 1), None);
        assert_eq!(target(1, &processes, &titles, 7, 1), None);
        assert_eq!(target(42, &processes, &titles, 7, 1), None);
    }
}
