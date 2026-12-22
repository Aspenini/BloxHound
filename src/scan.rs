//! Discover and rank Roblox `version-*` folders.

use std::cmp::Reverse;
use std::fs;
use std::io;
use std::path::Path;

use crate::folder::VersionFolder;

/// Collect `version-*` subdirs of `versions_dir` that contain Beta and/or Launcher, best first.
pub fn find_candidates(versions_dir: &Path) -> io::Result<Vec<VersionFolder>> {
    let mut candidates: Vec<VersionFolder> = fs::read_dir(versions_dir)?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("version-"))
        .filter_map(|e| VersionFolder::load(e.path()))
        .collect();
    sort_candidates(&mut candidates);
    Ok(candidates)
}

/// Sort best-first: has Beta, then PE version, then exe mtime, then dir mtime.
fn sort_candidates(candidates: &mut [VersionFolder]) {
    candidates.sort_by_cached_key(|c| Reverse(c.rank()));
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::constants::{BETA_EXE, LAUNCHER_EXE};
    use crate::folder::ClientExe;
    use crate::pe_version::FileVersion;

    fn exe(version: Option<[u32; 4]>, modified: u64) -> Option<ClientExe> {
        Some(ClientExe {
            path: "client.exe".into(),
            version: version.map(FileVersion),
            modified: at(modified),
        })
    }

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn folder(name: &str, beta: Option<ClientExe>, launcher: Option<ClientExe>) -> VersionFolder {
        VersionFolder {
            path: name.into(),
            beta,
            launcher,
            dir_modified: at(0),
        }
    }

    fn sorted_names(mut folders: Vec<VersionFolder>) -> Vec<String> {
        sort_candidates(&mut folders);
        folders.iter().map(VersionFolder::name).collect()
    }

    #[test]
    fn newest_version_wins_over_newer_timestamp() {
        let names = sorted_names(vec![
            folder("unknown", exe(None, 99), None),
            folder("old", exe(Some([0, 750, 0, 9]), 50), None),
            folder("new", exe(Some([0, 751, 0, 1]), 1), None),
        ]);
        assert_eq!(names, ["new", "old", "unknown"]);
    }

    #[test]
    fn timestamps_break_version_ties() {
        let mut dir_newer = folder("dir-newer", exe(None, 1), None);
        dir_newer.dir_modified = at(5);
        let names = sorted_names(vec![
            folder("oldest", exe(None, 1), None),
            dir_newer,
            folder("exe-newer", exe(None, 2), None),
        ]);
        assert_eq!(names, ["exe-newer", "dir-newer", "oldest"]);
    }

    #[test]
    fn launcher_only_folder_never_outranks_a_client() {
        let names = sorted_names(vec![
            folder("launcher", None, exe(Some([1, 6, 3, 172]), 99)),
            folder("client", exe(Some([0, 751, 0, 1]), 1), None),
        ]);
        assert_eq!(names, ["client", "launcher"]);
    }

    #[test]
    fn finds_only_version_folders_with_a_client() {
        let root = std::env::temp_dir().join(format!("bloxhound-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (dir, file) in [
            ("version-beta", BETA_EXE),
            ("version-launcher", LAUNCHER_EXE),
            ("version-studio", "RobloxStudioBeta.exe"),
            ("other", BETA_EXE),
        ] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::write(root.join(dir).join(file), "").unwrap();
        }
        fs::write(root.join("version-file"), "").unwrap();

        let found = find_candidates(&root).unwrap();
        fs::remove_dir_all(&root).unwrap();

        let names: Vec<String> = found.iter().map(VersionFolder::name).collect();
        assert_eq!(names, ["version-beta", "version-launcher"]);
    }
}
