//! Read Windows PE file version resources.

use std::fmt;
use std::path::Path;

/// A `major.minor.build.rev` file version. Ordered oldest to newest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FileVersion(pub [u32; 4]);

impl fmt::Display for FileVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, build, rev] = self.0;
        write!(f, "{major}.{minor}.{build}.{rev}")
    }
}

impl FileVersion {
    /// Parse a version string such as `0, 751, 0, 7511602` or `0.751.0.7511602`.
    fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split([',', '.']).map(|p| p.trim().parse().ok());
        let version = [
            parts.next()??,
            parts.next()??,
            parts.next()??,
            parts.next()??,
        ];
        parts.next().is_none().then_some(Self(version))
    }

    /// Combine the numeric version with the string one.
    ///
    /// The numeric fields are 16 bits wide, but Roblox revisions no longer fit: 7511602 is stored
    /// as 40498. Truncated values wrap around, so a newer client can look older. Use the string
    /// when it is the untruncated form of the same version, otherwise trust the numeric fields.
    fn resolve(fixed: Self, string: Option<&str>) -> Self {
        string
            .and_then(Self::parse)
            .filter(|full| full.0.map(|part| part & 0xffff) == fixed.0)
            .unwrap_or(fixed)
    }
}

/// Format an optional version, using `"?"` if missing.
pub fn format_version(v: Option<FileVersion>) -> String {
    v.map_or_else(|| "?".to_string(), |v| v.to_string())
}

/// Returns the version from the PE version resource, if present.
#[cfg(windows)]
pub fn get_file_version(path: &Path) -> Option<FileVersion> {
    let block = VersionBlock::load(path)?;
    let fixed = block.fixed_version()?;
    Some(FileVersion::resolve(
        fixed,
        block.file_version_string().as_deref(),
    ))
}

#[cfg(not(windows))]
pub fn get_file_version(_path: &Path) -> Option<FileVersion> {
    None
}

/// A loaded version resource.
#[cfg(windows)]
struct VersionBlock(Vec<u8>);

#[cfg(windows)]
impl VersionBlock {
    fn load(path: &Path) -> Option<Self> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW,
        };

        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: `wide` is NUL-terminated; a null handle pointer is allowed.
        let len = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), std::ptr::null_mut()) };
        if len == 0 {
            return None;
        }
        let mut block = vec![0u8; len as usize];
        // SAFETY: `block` is writable for exactly `len` bytes.
        let ok = unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, len, block.as_mut_ptr().cast()) };
        (ok != 0).then_some(Self(block))
    }

    /// Look up `key`, returning a pointer into the block and the length Windows reports for it
    /// (bytes for binary values, UTF-16 units for strings).
    fn query(&self, key: &str) -> Option<(*const u8, usize)> {
        use windows_sys::Win32::Storage::FileSystem::VerQueryValueW;

        let key: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
        let mut ptr = std::ptr::null_mut();
        let mut len = 0u32;
        // SAFETY: the block came from GetFileVersionInfoW and `key` is NUL-terminated.
        let ok =
            unsafe { VerQueryValueW(self.0.as_ptr().cast(), key.as_ptr(), &mut ptr, &mut len) };
        (ok != 0 && !ptr.is_null()).then_some((ptr.cast_const().cast(), len as usize))
    }

    fn fixed_version(&self) -> Option<FileVersion> {
        use windows_sys::Win32::Storage::FileSystem::VS_FIXEDFILEINFO;

        let (ptr, len) = self.query("\\")?;
        if len < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        // SAFETY: the value is large enough, and an unaligned read needs no alignment.
        let info = unsafe { ptr.cast::<VS_FIXEDFILEINFO>().read_unaligned() };
        if info.dwSignature != 0xfeef04bd {
            return None;
        }
        Some(FileVersion([
            info.dwFileVersionMS >> 16,
            info.dwFileVersionMS & 0xffff,
            info.dwFileVersionLS >> 16,
            info.dwFileVersionLS & 0xffff,
        ]))
    }

    /// The `FileVersion` string from the resource's first language.
    fn file_version_string(&self) -> Option<String> {
        let (ptr, len) = self.query("\\VarFileInfo\\Translation")?;
        if len < 4 {
            return None;
        }
        // SAFETY: the value holds at least two u16s: language, then code page.
        let [lang, codepage] = unsafe { ptr.cast::<[u16; 2]>().read_unaligned() };

        let key = format!("\\StringFileInfo\\{lang:04x}{codepage:04x}\\FileVersion");
        let (ptr, len) = self.query(&key)?;
        // SAFETY: Windows reports `len` UTF-16 units at `ptr`, inside the block.
        let units = (0..len).map(|i| unsafe { ptr.cast::<u16>().add(i).read_unaligned() });
        let text: Vec<u16> = units.take_while(|&u| u != 0).collect();
        String::from_utf16(&text).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_both_separators() {
        let expected = Some(FileVersion([0, 751, 0, 7511602]));
        assert_eq!(FileVersion::parse("0, 751, 0, 7511602"), expected);
        assert_eq!(FileVersion::parse("0.751.0.7511602"), expected);
    }

    #[test]
    fn rejects_malformed_strings() {
        for s in ["", "1.2.3", "1.2.3.4.5", "1.2.3.x", "1.2.3.4 (release)"] {
            assert_eq!(FileVersion::parse(s), None, "{s:?}");
        }
    }

    #[test]
    fn string_version_survives_16_bit_wraparound() {
        // 7536639 and 7536640 truncate to 65535 and 0.
        let older =
            FileVersion::resolve(FileVersion([0, 753, 0, 65535]), Some("0, 753, 0, 7536639"));
        let newer = FileVersion::resolve(FileVersion([0, 753, 0, 0]), Some("0, 753, 0, 7536640"));
        assert!(newer > older);
    }

    #[test]
    fn unrelated_or_missing_string_uses_numeric_version() {
        let fixed = FileVersion([0, 751, 0, 40498]);
        assert_eq!(FileVersion::resolve(fixed, Some("9.9.9.9")), fixed);
        assert_eq!(FileVersion::resolve(fixed, None), fixed);
    }

    #[cfg(windows)]
    #[test]
    fn reads_a_real_system_file() {
        let root = std::env::var_os("SystemRoot").unwrap();
        let dll = Path::new(&root).join("System32\\kernel32.dll");
        assert!(get_file_version(&dll).unwrap().0[0] >= 6);
        assert_eq!(get_file_version(Path::new("does-not-exist.exe")), None);
    }
}
