//! Launch the chosen Roblox client, with fallbacks.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::constants::{GLOBAL_LAUNCHER, PROTOCOL_FALLBACK};
use crate::folder::VersionFolder;

/// Try to start Roblox from `chosen`, falling back through executables then the protocol.
///
/// When `launcher_first` is true, prefer Launcher over Beta in the chosen folder.
pub fn launch_client(
    chosen: Option<&VersionFolder>,
    local_app_data: &Path,
    launcher_first: bool,
) -> Result<(), String> {
    let global_launcher = local_app_data.join(GLOBAL_LAUNCHER);

    println!("Launching...");
    for exe in launch_order(chosen, &global_launcher, launcher_first) {
        match spawn(exe) {
            Ok(()) => {
                println!("Launched: {}", exe.display());
                return Ok(());
            }
            Err(e) => println!("  skip {} -> {e}", exe.display()),
        }
    }

    println!("No executable could be started; trying protocol {PROTOCOL_FALLBACK}");
    opener::open(PROTOCOL_FALLBACK)
        .map_err(|e| format!("Failed to open {PROTOCOL_FALLBACK} {e}"))?;
    println!("Opened {PROTOCOL_FALLBACK}");
    Ok(())
}

/// Executables to try, in order.
fn launch_order<'a>(
    chosen: Option<&'a VersionFolder>,
    global_launcher: &'a Path,
    launcher_first: bool,
) -> Vec<&'a Path> {
    let beta = chosen.and_then(|c| c.beta.as_ref());
    let launcher = chosen.and_then(|c| c.launcher.as_ref());
    let local = if launcher_first {
        [launcher, beta]
    } else {
        [beta, launcher]
    };
    local
        .into_iter()
        .flatten()
        .map(|exe| exe.path.as_path())
        .chain(global_launcher.is_file().then_some(global_launcher))
        .collect()
}

/// Start `exe` in its own folder, detached from our standard streams so that a caller piping
/// BloxHound's output isn't left waiting for Roblox to close.
fn spawn(exe: &Path) -> io::Result<()> {
    keep_std_handles_private();
    let mut cmd = Command::new(exe);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
}

/// Stop child processes inheriting our standard streams.
///
/// Redirecting the child's streams isn't enough: Windows also hands it every inheritable handle we
/// hold, including the pipe we were given as stdout, which then stays open as long as Roblox does.
#[cfg(windows)]
fn keep_std_handles_private() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};

    for handle in [
        io::stdin().as_raw_handle(),
        io::stdout().as_raw_handle(),
        io::stderr().as_raw_handle(),
    ] {
        // SAFETY: only changes a flag; a missing or invalid handle makes the call fail harmlessly.
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
    }
}

#[cfg(not(windows))]
fn keep_std_handles_private() {}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use crate::folder::ClientExe;

    fn exe(path: &str) -> Option<ClientExe> {
        Some(ClientExe {
            path: path.into(),
            version: None,
            modified: SystemTime::UNIX_EPOCH,
        })
    }

    #[test]
    fn launcher_flag_swaps_the_order() {
        let folder = VersionFolder {
            path: "version-x".into(),
            beta: exe("beta"),
            launcher: exe("launcher"),
            dir_modified: SystemTime::UNIX_EPOCH,
        };
        let missing = Path::new("no-such-global-launcher");
        let order = |launcher_first| launch_order(Some(&folder), missing, launcher_first);
        assert_eq!(order(false), [Path::new("beta"), Path::new("launcher")]);
        assert_eq!(order(true), [Path::new("launcher"), Path::new("beta")]);
    }

    #[test]
    fn nothing_to_try_without_a_folder_or_global_launcher() {
        assert!(launch_order(None, Path::new("no-such-global-launcher"), false).is_empty());
    }
}
