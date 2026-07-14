//! Read Windows PE file version resources (VS_FIXEDFILEINFO).

use std::path::Path;

#[cfg(windows)]
#[repr(C)]
struct VsFixedFileInfo {
    _signature: u32,
    _struct_ver: u32,
    file_version_ms: u32,
    file_version_ls: u32,
    _rest: [u32; 9],
}

/// Returns `(major, minor, build, rev)` from the PE version resource, if present.
#[cfg(windows)]
pub fn get_file_version(path: &Path) -> Option<(u32, u32, u32, u32)> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        use winapi::um::winver::*;
        let mut handle: u32 = 0;
        let len = GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle);
        if len == 0 {
            return None;
        }
        let mut block = vec![0u8; len as usize];
        if GetFileVersionInfoW(wide.as_ptr(), 0, len, block.as_mut_ptr() as *mut _) == 0 {
            return None;
        }
        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut ver_len: u32 = 0;
        let root: [u16; 2] = ['\\' as u16, 0];
        if VerQueryValueW(
            block.as_ptr() as *const _,
            root.as_ptr(),
            &mut ptr,
            &mut ver_len,
        ) == 0
        {
            return None;
        }
        let fix = &*(ptr as *const VsFixedFileInfo);
        if fix._signature != 0xfeef04bd {
            return None;
        }
        let major = fix.file_version_ms >> 16;
        let minor = fix.file_version_ms & 0xffff;
        let build = fix.file_version_ls >> 16;
        let rev = fix.file_version_ls & 0xffff;
        Some((major, minor, build, rev))
    }
}

#[cfg(not(windows))]
pub fn get_file_version(_path: &Path) -> Option<(u32, u32, u32, u32)> {
    None
}

/// Format a version quad as `major.minor.build.rev`, or `"?"` if missing.
pub fn format_version(v: Option<(u32, u32, u32, u32)>) -> String {
    v.map(|v| format!("{}.{}.{}.{}", v.0, v.1, v.2, v.3))
        .unwrap_or_else(|| "?".to_string())
}
