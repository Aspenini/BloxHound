//! BloxHound — finds latest Roblox client in AppData Versions and launches it.
//! Add this .exe to Steam instead of the direct Roblox path so shortcuts survive client updates.

use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use chrono::{DateTime, Local, Utc};
use opener::open as open_url;

const ROBLOX_VERSIONS: &str = "Roblox\\Versions";
const BETA_EXE: &str = "RobloxPlayerBeta.exe";
const LAUNCHER_EXE: &str = "RobloxPlayerLauncher.exe";
const GLOBAL_LAUNCHER: &str = "Roblox\\RobloxPlayerLauncher.exe";
const PROTOCOL_FALLBACK: &str = "roblox-player:";

#[cfg(windows)]
#[repr(C)]
struct VsFixedFileInfo {
    _signature: u32,
    _struct_ver: u32,
    file_version_ms: u32,
    file_version_ls: u32,
    _rest: [u32; 9],
}

#[cfg(windows)]
fn get_file_version(path: &Path) -> Option<(u32, u32, u32, u32)> {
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
fn get_file_version(_path: &Path) -> Option<(u32, u32, u32, u32)> {
    None
}

struct VersionFolder {
    path: PathBuf,
    beta: Option<PathBuf>,
    launcher: Option<PathBuf>,
    dir_modified: SystemTime,
}

impl VersionFolder {
    fn version_for_sort(&self) -> Option<(u32, u32, u32, u32)> {
        self.beta
            .as_ref()
            .and_then(|p| get_file_version(p))
            .or_else(|| self.launcher.as_ref().and_then(|p| get_file_version(p)))
    }

    fn exe_modified_for_sort(&self) -> SystemTime {
        let mt = |p: &PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok();
        let t_beta = self.beta.as_ref().and_then(mt);
        let t_launcher = self.launcher.as_ref().and_then(mt);
        t_beta
            .or(t_launcher)
            .unwrap_or(SystemTime::UNIX_EPOCH)
    }

    fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("?")
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let check = args.iter().any(|a| a == "--check" || a == "-c");
    let launcher_first = args.iter().any(|a| a == "--launcher");
    if let Err(e) = run(check, launcher_first) {
        eprintln!("BloxHound error: {}", e);
        std::process::exit(1);
    }
}

fn format_time(t: SystemTime) -> String {
    let utc: DateTime<Utc> = t.into();
    utc.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

fn run(check_only: bool, launcher_first: bool) -> Result<(), String> {
    println!("BloxHound");
    println!("=========\n");

    let local_app_data = env::var("LOCALAPPDATA")
        .map_err(|_| "LOCALAPPDATA not set (not running on Windows?)".to_string())?;
    let versions_dir: PathBuf = [&local_app_data, ROBLOX_VERSIONS].iter().collect();

    println!("Scanning: {}", versions_dir.display());
    if !versions_dir.is_dir() {
        return Err(format!(
            "Roblox Versions folder not found: {}",
            versions_dir.display()
        ));
    }
    println!("  -> Found.\n");

    let mut candidates: Vec<VersionFolder> = Vec::new();
    for e in fs::read_dir(&versions_dir).map_err(|e| format!("Cannot read dir: {}", e))? {
        let e = match e {
            Ok(x) => x,
            _ => continue,
        };
        let path = e.path();
        if !path.is_dir() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if !name.starts_with("version-") {
            continue;
        }
        let beta = path.join(BETA_EXE);
        let launcher = path.join(LAUNCHER_EXE);
        let has_beta = beta.is_file();
        let has_launcher = launcher.is_file();
        if !has_beta && !has_launcher {
            continue;
        }
        let dir_modified = fs::metadata(&path)
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        candidates.push(VersionFolder {
            path,
            beta: has_beta.then_some(beta),
            launcher: has_launcher.then_some(launcher),
            dir_modified,
        });
    }

    if candidates.is_empty() {
        return Err(format!(
            "No version-* folders with {} and/or {} found in {}",
            BETA_EXE,
            LAUNCHER_EXE,
            versions_dir.display()
        ));
    }

    println!(
        "Candidates ({} with {} and/or {}):",
        candidates.len(),
        BETA_EXE,
        LAUNCHER_EXE
    );
    for c in &candidates {
        let ver_str = c
            .version_for_sort()
            .map(|v| format!("{}.{}.{}.{}", v.0, v.1, v.2, v.3))
            .unwrap_or_else(|| "?".to_string());
        println!(
            "  - {}  ver {}  dir {}",
            c.name(),
            ver_str,
            format_time(c.dir_modified)
        );
    }

    candidates.sort_by(|a, b| {
        let va = a.version_for_sort();
        let vb = b.version_for_sort();
        match (va, vb) {
            (Some(via), Some(vib)) => {
                (vib.0, vib.1, vib.2, vib.3).cmp(&(via.0, via.1, via.2, via.3))
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(|| {
            a.exe_modified_for_sort()
                .partial_cmp(&b.exe_modified_for_sort())
                .unwrap_or(Ordering::Equal)
                .reverse()
        })
        .then_with(|| {
            a.dir_modified
                .partial_cmp(&b.dir_modified)
                .unwrap_or(Ordering::Equal)
                .reverse()
        })
    });

    let chosen = &candidates[0];
    println!("\nChosen: {}", chosen.name());
    println!("  Path: {}", chosen.path.display());
    if let Some(ref p) = chosen.beta {
        let v = get_file_version(p)
            .map(|v| format!("{}.{}.{}.{}", v.0, v.1, v.2, v.3))
            .unwrap_or_else(|| "?".to_string());
        println!("  {} (ver {})", p.display(), v);
    }
    if let Some(ref p) = chosen.launcher {
        let v = get_file_version(p)
            .map(|v| format!("{}.{}.{}.{}", v.0, v.1, v.2, v.3))
            .unwrap_or_else(|| "?".to_string());
        println!("  {} (ver {})", p.display(), v);
    }
    println!();

    if check_only {
        println!("[ --check ] Not launching.");
        return Ok(());
    }

    let global_launcher: PathBuf = [&local_app_data, GLOBAL_LAUNCHER].iter().collect();

    let try_spawn = |exe: &Path| -> Result<bool, String> {
        let mut cmd = Command::new(exe);
        cmd.current_dir(&chosen.path);
        match cmd.spawn() {
            Ok(_) => Ok(true),
            Err(e) => Err(format!("{}: {}", exe.display(), e)),
        }
    };

    let order_beta_then_launcher = [
        chosen.beta.as_deref(),
        chosen.launcher.as_deref(),
        Some(global_launcher.as_path()).filter(|p| p.is_file()),
    ];
    let order_launcher_then_beta = [
        chosen.launcher.as_deref(),
        chosen.beta.as_deref(),
        Some(global_launcher.as_path()).filter(|p| p.is_file()),
    ];
    let chain = if launcher_first {
        &order_launcher_then_beta[..]
    } else {
        &order_beta_then_launcher[..]
    };

    if launcher_first {
        println!("Launch order: Launcher first (--launcher)\n");
    }

    println!("Launching...");
    for opt in chain {
        if let Some(exe) = opt {
            match try_spawn(exe) {
                Ok(true) => {
                    println!("Launched: {}", exe.display());
                    println!("Exiting.");
                    return Ok(());
                }
                Ok(false) => {}
                Err(msg) => {
                    println!("  skip {} -> {}", exe.display(), msg);
                }
            }
        }
    }

    println!("Exe launch failed; trying protocol {}.", PROTOCOL_FALLBACK);
    open_url(PROTOCOL_FALLBACK).map_err(|e| format!("Failed to open {}: {}", PROTOCOL_FALLBACK, e))?;
    println!("Opened {}. Exiting.", PROTOCOL_FALLBACK);
    Ok(())
}
