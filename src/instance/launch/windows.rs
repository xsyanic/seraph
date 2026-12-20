// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

#[cfg(windows)]
use std::path::Path;
#[cfg(any(windows, test))]
use std::path::PathBuf;

use crate::config::settings::{CpuPriority, GpuMode};

#[cfg(any(windows, test))]
fn strip_extended_length_prefix(path: PathBuf) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path
    }
}

#[cfg(windows)]
pub(crate) fn normalize_executable_path(java_path: &str) -> PathBuf {
    let candidate = Path::new(java_path);
    let resolved = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else if candidate.components().count() > 1 {
        std::path::absolute(candidate).unwrap_or_else(|_| candidate.to_path_buf())
    } else {
        which::which(java_path)
            .or_else(|_| std::path::absolute(candidate))
            .unwrap_or_else(|_| candidate.to_path_buf())
    };
    let canonical = std::fs::canonicalize(&resolved).unwrap_or(resolved);
    strip_extended_length_prefix(canonical)
}

#[cfg(any(windows, test))]
pub(crate) fn merge_gpu_preference(existing: Option<&str>, mode: GpuMode) -> Option<String> {
    let mut parts: Vec<String> = existing
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|entry| {
            !entry.is_empty() && !entry.to_ascii_lowercase().starts_with("gpupreference=")
        })
        .map(str::to_owned)
        .collect();

    let pref = match mode {
        GpuMode::System => None,
        GpuMode::PowerSaving => Some("GpuPreference=1"),
        GpuMode::HighPerformance => Some("GpuPreference=2"),
    };
    if let Some(pref) = pref {
        parts.insert(0, pref.to_owned());
    }

    if parts.is_empty() {
        None
    } else {
        let mut value = parts.join(";");
        value.push(';');
        Some(value)
    }
}

pub(crate) fn is_windows_10_or_later() -> bool {
    #[cfg(windows)]
    {
        platform::is_windows_10_or_later()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub(crate) fn apply_gpu_preference(java_path: &str, mode: GpuMode) {
    #[cfg(windows)]
    platform::apply_gpu_preference(java_path, mode);
    #[cfg(not(windows))]
    let _ = (java_path, mode);
}

pub(crate) fn apply_cpu_priority(child: &tokio::process::Child, priority: CpuPriority) {
    #[cfg(windows)]
    platform::apply_cpu_priority(child, priority);
    #[cfg(not(windows))]
    let _ = (child, priority);
}

#[cfg(windows)]
mod platform {
    use std::{ffi::OsStr, io, os::windows::ffi::OsStrExt, sync::OnceLock};

    use windows_sys::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS},
        System::{
            Registry::{
                HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE,
                REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_DWORD, RegCloseKey, RegCreateKeyExW,
                RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
            },
            Threading::{
                ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS,
                IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_CREATION_FLAGS,
                REALTIME_PRIORITY_CLASS, SetPriorityClass,
            },
        },
    };

    use super::*;

    const USER_GPU_PREFERENCES_KEY: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
    const CURRENT_VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    const MAJOR_VERSION_VALUE: &str = "CurrentMajorVersionNumber";

    struct RegistryKey(HKEY);

    impl Drop for RegistryKey {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` was opened/created by a Windows registry API and is closed once.
                unsafe {
                    RegCloseKey(self.0);
                }
            }
        }
    }

    fn wide_null(value: impl AsRef<OsStr>) -> Vec<u16> {
        value.as_ref().encode_wide().chain(Some(0)).collect()
    }

    pub(super) fn is_windows_10_or_later() -> bool {
        static IS_WIN10_PLUS: OnceLock<bool> = OnceLock::new();
        *IS_WIN10_PLUS.get_or_init(|| {
            let subkey = wide_null(CURRENT_VERSION_KEY);
            let value_name = wide_null(MAJOR_VERSION_VALUE);
            let mut major: u32 = 0;
            let mut size = std::mem::size_of::<u32>() as u32;
            // SAFETY: pointers are valid for the duration of the call and `size` matches `major`.
            let status = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    subkey.as_ptr(),
                    value_name.as_ptr(),
                    RRF_RT_REG_DWORD,
                    std::ptr::null_mut(),
                    (&mut major as *mut u32).cast(),
                    &mut size,
                )
            };
            status == ERROR_SUCCESS && major >= 10
        })
    }

    fn read_reg_sz(key: HKEY, value_name: &[u16]) -> Result<Option<String>, io::Error> {
        let mut size: u32 = 0;
        let mut value_type: u32 = 0;
        // SAFETY: querying required buffer size with null output pointer.
        let status = unsafe {
            RegQueryValueExW(
                key,
                value_name.as_ptr(),
                std::ptr::null(),
                &mut value_type,
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS && status != ERROR_MORE_DATA {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        if value_type != REG_SZ {
            return Ok(None);
        }
        let word_len = (size as usize).div_ceil(2);
        let mut buffer = vec![0u16; word_len.max(1)];
        let mut actual_size = (buffer.len() * 2) as u32;
        // SAFETY: `buffer` is properly sized and valid for `actual_size` bytes.
        let status = unsafe {
            RegQueryValueExW(
                key,
                value_name.as_ptr(),
                std::ptr::null(),
                &mut value_type,
                buffer.as_mut_ptr().cast(),
                &mut actual_size,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let words = (actual_size as usize) / 2;
        let slice = &buffer[..words.min(buffer.len())];
        let trimmed = match slice.iter().position(|&unit| unit == 0) {
            Some(end) => &slice[..end],
            None => slice,
        };
        Ok(Some(String::from_utf16_lossy(trimmed)))
    }

    pub(super) fn apply_gpu_preference(java_path: &str, mode: GpuMode) {
        if !is_windows_10_or_later() {
            tracing::debug!("Skipping GPU preference: requires Windows 10 or later");
            return;
        }
        let executable = normalize_executable_path(java_path);
        let exe_key = wide_null(&executable);
        let subkey = wide_null(USER_GPU_PREFERENCES_KEY);

        let existing = {
            let mut key: HKEY = std::ptr::null_mut();
            // SAFETY: null-terminated subkey string and valid out-pointer.
            let status = unsafe {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    subkey.as_ptr(),
                    0,
                    KEY_QUERY_VALUE,
                    &mut key,
                )
            };
            if status == ERROR_FILE_NOT_FOUND {
                None
            } else if status != ERROR_SUCCESS {
                tracing::warn!(
                    "Failed to open DirectX GPU preferences registry key: {}",
                    io::Error::from_raw_os_error(status as i32)
                );
                return;
            } else {
                let key = RegistryKey(key);
                match read_reg_sz(key.0, &exe_key) {
                    Ok(value) => value,
                    Err(error) => {
                        tracing::warn!(
                            "Failed to read GPU preference for {}: {error}",
                            executable.display()
                        );
                        return;
                    }
                }
            }
        };

        let desired = merge_gpu_preference(existing.as_deref(), mode);
        if existing == desired {
            return;
        }

        match desired {
            Some(value) => {
                let mut key: HKEY = std::ptr::null_mut();
                // SAFETY: creates or opens HKCU\Software\Microsoft\DirectX\UserGpuPreferences.
                let status = unsafe {
                    RegCreateKeyExW(
                        HKEY_CURRENT_USER,
                        subkey.as_ptr(),
                        0,
                        std::ptr::null(),
                        REG_OPTION_NON_VOLATILE,
                        KEY_SET_VALUE,
                        std::ptr::null(),
                        &mut key,
                        std::ptr::null_mut(),
                    )
                };
                if status != ERROR_SUCCESS {
                    tracing::warn!(
                        "Failed to open/create DirectX GPU preferences registry key: {}",
                        io::Error::from_raw_os_error(status as i32)
                    );
                    return;
                }
                let key = RegistryKey(key);
                let data = wide_null(&value);
                let byte_len = (data.len() * std::mem::size_of::<u16>()) as u32;
                // SAFETY: `data` is null-terminated UTF-16 and `byte_len` matches its exact byte size.
                let status = unsafe {
                    RegSetValueExW(
                        key.0,
                        exe_key.as_ptr(),
                        0,
                        REG_SZ,
                        data.as_ptr().cast(),
                        byte_len,
                    )
                };
                if status != ERROR_SUCCESS {
                    tracing::warn!(
                        "Failed to set GPU preference '{}' for {}: {}",
                        value,
                        executable.display(),
                        io::Error::from_raw_os_error(status as i32)
                    );
                } else {
                    tracing::info!(
                        "Set Windows GPU mode for {} to {} ({})",
                        executable.display(),
                        mode,
                        value
                    );
                }
            }
            None => {
                let mut key: HKEY = std::ptr::null_mut();
                // SAFETY: opens existing key to remove the obsolete GPU preference value.
                let status = unsafe {
                    RegOpenKeyExW(
                        HKEY_CURRENT_USER,
                        subkey.as_ptr(),
                        0,
                        KEY_SET_VALUE,
                        &mut key,
                    )
                };
                if status == ERROR_FILE_NOT_FOUND {
                    return;
                }
                if status != ERROR_SUCCESS {
                    tracing::warn!(
                        "Failed to open DirectX GPU preferences registry key for removal: {}",
                        io::Error::from_raw_os_error(status as i32)
                    );
                    return;
                }
                let key = RegistryKey(key);
                // SAFETY: `exe_key` is null-terminated UTF-16 and `key.0` is open with KEY_SET_VALUE.
                let status = unsafe { RegDeleteValueW(key.0, exe_key.as_ptr()) };
                if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
                    tracing::warn!(
                        "Failed to clear GPU preference for {}: {}",
                        executable.display(),
                        io::Error::from_raw_os_error(status as i32)
                    );
                } else {
                    tracing::info!(
                        "Cleared Windows GPU mode override for {} (Let Windows decide)",
                        executable.display()
                    );
                }
            }
        }
    }

    fn priority_class(priority: CpuPriority) -> PROCESS_CREATION_FLAGS {
        match priority {
            CpuPriority::Low => IDLE_PRIORITY_CLASS,
            CpuPriority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
            CpuPriority::Normal => NORMAL_PRIORITY_CLASS,
            CpuPriority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
            CpuPriority::High => HIGH_PRIORITY_CLASS,
            CpuPriority::Realtime => REALTIME_PRIORITY_CLASS,
        }
    }

    pub(super) fn apply_cpu_priority(child: &tokio::process::Child, priority: CpuPriority) {
        let Some(handle) = child.raw_handle() else {
            tracing::warn!("Could not set CPU priority to {priority}: process handle unavailable");
            return;
        };
        let class = priority_class(priority);
        // SAFETY: `handle` is the live handle owned by `child` for the duration of this call.
        if unsafe { SetPriorityClass(handle, class) } == 0 {
            let error = io::Error::last_os_error();
            tracing::warn!("Failed to set Java process CPU priority to {priority}: {error}");
        } else {
            tracing::info!("Set Java process CPU priority to {priority}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_extended_length_prefix_handles_drive_and_unc_paths() {
        assert_eq!(
            strip_extended_length_prefix(PathBuf::from(r"\\?\C:\Java\bin\java.exe")),
            PathBuf::from(r"C:\Java\bin\java.exe")
        );
        assert_eq!(
            strip_extended_length_prefix(PathBuf::from(r"\\?\UNC\server\share\java.exe")),
            PathBuf::from(r"\\server\share\java.exe")
        );
        assert_eq!(
            strip_extended_length_prefix(PathBuf::from(r"C:\Java\bin\java.exe")),
            PathBuf::from(r"C:\Java\bin\java.exe")
        );
    }

    #[test]
    fn merge_gpu_preference_updates_and_preserves_other_flags() {
        assert_eq!(merge_gpu_preference(None, GpuMode::System), None);
        assert_eq!(
            merge_gpu_preference(None, GpuMode::PowerSaving).as_deref(),
            Some("GpuPreference=1;")
        );
        assert_eq!(
            merge_gpu_preference(None, GpuMode::HighPerformance).as_deref(),
            Some("GpuPreference=2;")
        );
        assert_eq!(
            merge_gpu_preference(Some("GpuPreference=2;"), GpuMode::System),
            None
        );
        assert_eq!(
            merge_gpu_preference(
                Some("AutoHDREnable=1;GpuPreference=1;"),
                GpuMode::HighPerformance
            )
            .as_deref(),
            Some("GpuPreference=2;AutoHDREnable=1;")
        );
        assert_eq!(
            merge_gpu_preference(Some("AutoHDREnable=1;GpuPreference=2;"), GpuMode::System)
                .as_deref(),
            Some("AutoHDREnable=1;")
        );
    }
}
