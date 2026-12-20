// SPDX-FileCopyrightText: 2026 Constantin Bauer
// SPDX-License-Identifier: GPL-3.0-only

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
        merge_gpu_preference(Some("AutoHDREnable=1;GpuPreference=2;"), GpuMode::System).as_deref(),
        Some("AutoHDREnable=1;")
    );
}
