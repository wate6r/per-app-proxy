//! Windows process monitor.
//!
//! Uses `CreateToolhelp32Snapshot` to enumerate running processes.
//! Zero business logic: this module only reads the OS process table.

use crate::error::ProjectError;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

/// Information about a running process.
#[derive(Debug, Clone)]
pub struct ProcessInfo {
    /// Process ID.
    pub pid: u32,
    /// Executable name (e.g. `"explorer.exe"`).
    pub exe_name: String,
    /// Full path to the executable, if resolvable.
    /// Currently always `None`; will be implemented in a later milestone.
    pub full_path: Option<String>,
}

/// Snapshot-based process enumerator.
#[derive(Default)]
pub struct ProcessMonitor;

impl ProcessMonitor {
    /// Creates a new process monitor.
    pub fn new() -> Self {
        Self
    }

    /// Takes a snapshot of all currently running user-visible processes.
    pub fn snapshot(&self) -> Result<Vec<ProcessInfo>, ProjectError> {
        let handle = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.map_err(|e| {
            ProjectError::Io(std::io::Error::other(format!(
                "CreateToolhelp32Snapshot failed: {}",
                e
            )))
        })?;

        let mut processes = Vec::new();

        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        unsafe {
            if Process32FirstW(handle, &mut entry).is_ok() {
                loop {
                    let exe_name = String::from_utf16_lossy(&entry.szExeFile)
                        .trim_end_matches('\0')
                        .to_string();

                    if !exe_name.is_empty() {
                        processes.push(ProcessInfo {
                            pid: entry.th32ProcessID,
                            exe_name,
                            full_path: None,
                        });
                    }

                    if Process32NextW(handle, &mut entry).is_err() {
                        break;
                    }
                }
            }
        }

        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(handle);
        }

        Ok(processes)
    }
}
