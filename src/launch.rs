//! Launch the chosen Roblox client, with fallbacks.

use std::path::{Path, PathBuf};
use std::process::Command;

use opener::open as open_url;

use crate::constants::{GLOBAL_LAUNCHER, PROTOCOL_FALLBACK};
use crate::folder::VersionFolder;

/// Try to start Roblox from `chosen`, falling back through executables then the protocol.
///
/// When `launcher_first` is true, prefer Launcher over Beta in the chosen folder.
pub fn launch_client(
    chosen: &VersionFolder,
    local_app_data: &str,
    launcher_first: bool,
) -> Result<(), String> {
    let global_launcher: PathBuf = [local_app_data, GLOBAL_LAUNCHER].iter().collect();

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
    open_url(PROTOCOL_FALLBACK)
        .map_err(|e| format!("Failed to open {}: {}", PROTOCOL_FALLBACK, e))?;
    println!("Opened {}. Exiting.", PROTOCOL_FALLBACK);
    Ok(())
}
