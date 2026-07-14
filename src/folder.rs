//! A `version-*` folder under Roblox Versions that contains a client executable.

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::pe_version::get_file_version;

pub struct VersionFolder {
    pub path: PathBuf,
    pub beta: Option<PathBuf>,
    pub launcher: Option<PathBuf>,
    pub dir_modified: SystemTime,
}

impl VersionFolder {
    pub fn version_for_sort(&self) -> Option<(u32, u32, u32, u32)> {
        self.beta
            .as_ref()
            .and_then(|p| get_file_version(p))
            .or_else(|| self.launcher.as_ref().and_then(|p| get_file_version(p)))
    }

    pub fn exe_modified_for_sort(&self) -> SystemTime {
        let mt = |p: &PathBuf| fs::metadata(p).and_then(|m| m.modified()).ok();
        let t_beta = self.beta.as_ref().and_then(mt);
        let t_launcher = self.launcher.as_ref().and_then(mt);
        t_beta
            .or(t_launcher)
            .unwrap_or(SystemTime::UNIX_EPOCH)
    }

    pub fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("?")
    }
}

/// Format a [`SystemTime`] as a local `YYYY-MM-DD HH:MM:SS` string.
pub fn format_time(t: SystemTime) -> String {
    use chrono::{DateTime, Local, Utc};
    let utc: DateTime<Utc> = t.into();
    utc.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}
