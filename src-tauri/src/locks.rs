//! Names the program holding a file in a folder, so a failed swap can say
//! "close OneDrive" instead of a bare access-denied error.

use std::path::{Path, PathBuf};

/// Restart Manager takes a list of files, not a folder; a session folder has a
/// few dozen, so this only guards against walking something huge by mistake.
const MAX_FILES: usize = 256;

pub struct Holder {
    pub name: String,
    pub pid: u32,
}

/// Programs with a file under `dir` open, one entry per process. Empty when
/// nothing is found or the lookup itself fails: this only improves a message.
pub fn holders(dir: &Path) -> Vec<Holder> {
    let mut files = Vec::new();
    collect_files(dir, &mut files);
    if files.is_empty() {
        return Vec::new();
    }
    let mut found = rm::holders(&files);
    found.sort_by_key(|h| h.pid);
    found.dedup_by_key(|h| h.pid);
    found
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        match entry.file_type() {
            Ok(t) if t.is_dir() => collect_files(&entry.path(), out),
            Ok(_) => out.push(entry.path()),
            Err(_) => {}
        }
    }
}

/// A plain sentence for the user about what is blocking `dir`.
pub fn describe(dir: &Path) -> String {
    let mut names: Vec<String> = Vec::new();
    for h in holders(dir) {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&h.name)) {
            names.push(h.name);
        }
    }
    sentence(&names)
}

fn sentence(names: &[String]) -> String {
    match names {
        [] => "Another program (often OneDrive, antivirus or an open Explorer window) is using the session folder. Close it and try again.".into(),
        [one] => format!("{one} is using a file in the session folder. Close it and try again."),
        [rest @ .., last] => format!(
            "{} and {last} are using files in the session folder. Close them and try again.",
            rest.join(", ")
        ),
    }
}

#[cfg(windows)]
mod rm {
    use super::Holder;
    use std::{os::windows::ffi::OsStrExt, path::PathBuf};
    use sysinfo::{Pid, ProcessesToUpdate, System};
    use windows::{
        Win32::{
            Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS},
            System::RestartManager::{
                CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
                RmStartSession,
            },
        },
        core::{PCWSTR, PWSTR},
    };

    /// Ends the Restart Manager session on every return path; sessions are a
    /// limited system-wide resource.
    struct Session(u32);

    impl Drop for Session {
        fn drop(&mut self) {
            unsafe {
                let _ = RmEndSession(self.0);
            }
        }
    }

    pub fn holders(files: &[PathBuf]) -> Vec<Holder> {
        let wide: Vec<Vec<u16>> = files
            .iter()
            .map(|f| f.as_os_str().encode_wide().chain([0]).collect())
            .collect();
        let names: Vec<PCWSTR> = wide.iter().map(|w| PCWSTR(w.as_ptr())).collect();

        let mut handle = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        if unsafe { RmStartSession(&mut handle, None, PWSTR(key.as_mut_ptr())) } != ERROR_SUCCESS {
            return Vec::new();
        }
        let session = Session(handle);
        if unsafe { RmRegisterResources(session.0, Some(&names), None, None) } != ERROR_SUCCESS {
            return Vec::new();
        }

        // The holder count can grow between calls, so ask again with the size
        // it reports until the list fits.
        let mut infos: Vec<RM_PROCESS_INFO> = Vec::new();
        for _ in 0..5 {
            let (mut needed, mut count, mut reasons) = (0u32, infos.len() as u32, 0u32);
            let buf = (!infos.is_empty()).then_some(infos.as_mut_ptr());
            let err = unsafe { RmGetList(session.0, &mut needed, &mut count, buf, &mut reasons) };
            if err == ERROR_MORE_DATA {
                infos.resize(needed as usize, RM_PROCESS_INFO::default());
                continue;
            }
            if err != ERROR_SUCCESS {
                return Vec::new();
            }
            infos.truncate(count as usize);
            return infos.iter().map(holder).collect();
        }
        Vec::new()
    }

    /// The exe name ("OneDrive.exe") is what users recognise in Task Manager;
    /// Restart Manager's friendly name is the fallback.
    fn holder(info: &RM_PROCESS_INFO) -> Holder {
        let pid = info.Process.dwProcessId;
        let name = exe_name(pid).unwrap_or_else(|| {
            let len = info.strAppName.iter().position(|&c| c == 0).unwrap_or(0);
            String::from_utf16_lossy(&info.strAppName[..len])
        });
        let name = if name.is_empty() {
            format!("Process {pid}")
        } else {
            name
        };
        Holder { name, pid }
    }

    fn exe_name(pid: u32) -> Option<String> {
        let pid = Pid::from_u32(pid);
        let mut sys = System::new().ok()?;
        sys.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        sys.process(pid)
            .map(|p| p.name().to_string_lossy().into_owned())
    }
}

#[cfg(not(windows))]
mod rm {
    use super::Holder;
    use std::path::PathBuf;

    pub fn holders(_: &[PathBuf]) -> Vec<Holder> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn names_the_process_holding_a_file() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir =
            std::env::temp_dir().join(format!("riot-switcher-test-holder-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub").join("s.yaml"), "x").unwrap();
        let lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(dir.join("sub").join("s.yaml"))
            .unwrap();
        let found = holders(&dir);
        let msg = describe(&dir);
        drop(lock);
        fs::remove_dir_all(&dir).unwrap();
        let me = found.iter().find(|h| h.pid == std::process::id());
        let me = me.expect("our own process should be listed as holding the file");
        assert!(me.name.to_ascii_lowercase().ends_with(".exe"));
        assert!(msg.contains(&me.name), "{msg}");
    }

    #[test]
    fn sentences() {
        assert!(sentence(&[]).starts_with("Another program"));
        assert_eq!(
            sentence(&["OneDrive.exe".into()]),
            "OneDrive.exe is using a file in the session folder. Close it and try again."
        );
        assert_eq!(
            sentence(&["a.exe".into(), "b.exe".into(), "c.exe".into()]),
            "a.exe, b.exe and c.exe are using files in the session folder. Close them and try again."
        );
    }
}
