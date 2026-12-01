//! Windows-specific integration.
//!
//! Clipboard access uses `arboard`, which opens the Win32 clipboard only for the
//! duration of each operation. Change detection is polling-based here for a
//! single reason: `AddClipboardFormatListener` requires a message-only window
//! owned by the UI thread, while all clipboard work is serialised on the monitor
//! thread. Polling the clipboard is cheap (a single `IsClipboardFormatAvailable`
//! + read per interval) and keeps one owner for the clipboard.
//!
//! Source attribution reads the foreground window's process image path. Note
//! that Windows blocks this for elevated processes (UIPI); attribution is
//! therefore best-effort and never used for duplicate detection.

use clipforge_core::SourceApplication;

use super::PlatformCapabilities;

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        background_monitoring: true,
        source_attribution: true,
        notes: "Elevated applications cannot be identified from a non-elevated ClipForge. Source attribution is best-effort.",
    }
}

pub fn foreground_application() -> Option<SourceApplication> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId,
    };

    const MAX_PATH_CHARS: usize = 1024;

    // SAFETY: all handles are checked for null and closed on every path; the
    // buffer is sized to MAX_PATH_CHARS and its length is reported by the API.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return None;
        }

        let mut process_id: u32 = 0;
        if GetWindowThreadProcessId(window, &mut process_id) == 0 || process_id == 0 {
            return None;
        }

        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
        if process.is_null() {
            return None;
        }

        let mut buffer = [0u16; MAX_PATH_CHARS];
        let mut length = buffer.len() as u32;
        let succeeded = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut length,
        );
        CloseHandle(process);
        if succeeded == 0 || length == 0 {
            return None;
        }

        let path = OsString::from_wide(&buffer[..length as usize]);
        let executable = std::path::Path::new(&path)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())?;
        let friendly = std::path::Path::new(&executable)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .filter(|stem| !stem.is_empty());
        Some(SourceApplication {
            name: friendly,
            id: Some(executable),
        })
    }
}
