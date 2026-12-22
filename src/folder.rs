//! A `version-*` folder under Roblox Versions that contains a client executable.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::constants::{BETA_EXE, LAUNCHER_EXE};
use crate::pe_version::{FileVersion, get_file_version};

/// A client executable and the details used to rank it.
pub struct ClientExe {
    pub path: PathBuf,
    pub version: Option<FileVersion>,
    pub modified: SystemTime,
}

impl ClientExe {
    fn load(path: PathBuf) -> Option<Self> {
        path.is_file().then(|| Self {
            version: get_file_version(&path),
            modified: modified(&path),
            path,
        })
    }
}

pub struct VersionFolder {
    pub path: PathBuf,
    pub beta: Option<ClientExe>,
    pub launcher: Option<ClientExe>,
    pub dir_modified: SystemTime,
}

impl VersionFolder {
    /// Inspect `path`, returning `None` if it holds neither client executable.
    pub fn load(path: PathBuf) -> Option<Self> {
        let beta = ClientExe::load(path.join(BETA_EXE));
        let launcher = ClientExe::load(path.join(LAUNCHER_EXE));
        if beta.is_none() && launcher.is_none() {
            return None;
        }
        Some(Self {
            dir_modified: modified(&path),
            path,
            beta,
            launcher,
        })
    }

    /// The executable that represents this folder: Beta if present, else Launcher.
    fn primary(&self) -> Option<&ClientExe> {
        self.beta.as_ref().or(self.launcher.as_ref())
    }

    pub fn version(&self) -> Option<FileVersion> {
        self.primary().and_then(|exe| exe.version)
    }

    /// Sort key; the greatest is the best folder to launch.
    ///
    /// Having Beta comes first because Launcher uses its own version scheme (1.x against the
    /// client's 0.x), so comparing the two would let a stale Launcher win.
    pub fn rank(&self) -> impl Ord + use<> {
        (
            self.beta.is_some(),
            self.version(),
            self.primary().map(|exe| exe.modified),
            self.dir_modified,
        )
    }

    pub fn name(&self) -> String {
        self.path
            .file_name()
            .map_or_else(|| "?".into(), |n| n.to_string_lossy().into_owned())
    }
}

/// Modification time, or the epoch if it can't be read.
fn modified(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH)
}

/// Format a [`SystemTime`] as a local `YYYY-MM-DD HH:MM:SS` string.
pub fn format_time(t: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(t)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}
