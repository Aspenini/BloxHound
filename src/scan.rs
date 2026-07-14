//! Discover and rank Roblox `version-*` folders.

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::constants::{BETA_EXE, LAUNCHER_EXE};
use crate::folder::VersionFolder;

/// Collect `version-*` subdirs of `versions_dir` that contain Beta and/or Launcher.
pub fn find_candidates(versions_dir: &Path) -> Result<Vec<VersionFolder>, String> {
    let mut candidates: Vec<VersionFolder> = Vec::new();
    for e in fs::read_dir(versions_dir).map_err(|e| format!("Cannot read dir: {}", e))? {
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
    Ok(candidates)
}

/// Sort newest-first: PE version, then exe mtime, then dir mtime.
pub fn sort_candidates(candidates: &mut [VersionFolder]) {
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
}

/// Full path to `%LOCALAPPDATA%\Roblox\Versions`.
pub fn versions_dir(local_app_data: &str) -> PathBuf {
    [local_app_data, crate::constants::ROBLOX_VERSIONS]
        .iter()
        .collect()
}
