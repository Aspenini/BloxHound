//! BloxHound — finds latest Roblox client in AppData Versions and launches RobloxPlayerBeta.exe.
//! Add this .exe to Steam instead of the direct Roblox path so shortcuts survive client updates.

use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

use chrono::{DateTime, Local};

const ROBLOX_REL_PATH: &str = "Roblox\\Versions";
const EXE_NAME: &str = "RobloxPlayerBeta.exe";

fn main() {
    let check = env::args().any(|a| a == "--check" || a == "-c");
    if let Err(e) = run(check) {
        eprintln!("BloxHound error: {}", e);
        std::process::exit(1);
    }
}

fn format_modified(t: SystemTime) -> String {
    DateTime::<Local>::from(t)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

fn run(check_only: bool) -> Result<(), String> {
    println!("BloxHound");
    println!("=========\n");

    let local_app_data = env::var("LOCALAPPDATA")
        .map_err(|_| "LOCALAPPDATA not set (not running on Windows?)".to_string())?;
    let versions_dir: PathBuf = [&local_app_data, ROBLOX_REL_PATH].iter().collect();

    println!("Looking in: {}", versions_dir.display());

    if !versions_dir.is_dir() {
        return Err(format!(
            "Roblox Versions folder not found: {}",
            versions_dir.display()
        ));
    }
    println!("  -> Found Versions folder.\n");

    let mut version_dirs: Vec<fs::DirEntry> = fs::read_dir(&versions_dir)
        .map_err(|e| format!("Cannot read Versions dir: {}", e))?
        .filter_map(Result::ok)
        .filter(|e| {
            e.path().is_dir()
                && e.path()
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map_or(false, |n| n.starts_with("version-"))
        })
        .collect();

    if version_dirs.is_empty() {
        return Err(format!(
            "No version-* folders found in {}",
            versions_dir.display()
        ));
    }

    println!("Scanning version-* folders ({} found):", version_dirs.len());
    let modified = |e: &fs::DirEntry| {
        e.metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH)
    };
    for e in &version_dirs {
        let path = e.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        println!("  - {}  (modified {})", name, format_modified(modified(e)));
    }

    version_dirs.sort_by(|a, b| {
        let ta = modified(a);
        let tb = modified(b);
        ta.partial_cmp(&tb).unwrap_or(Ordering::Equal).reverse()
    });

    let latest = version_dirs.first().unwrap();
    let latest_path = latest.path();
    let exe_path = latest_path.join(EXE_NAME);
    let latest_name = latest_path.file_name().and_then(|n| n.to_str()).unwrap_or("?");

    println!("\nSelected latest: {}", latest_name);
    println!("  Path: {}", latest_path.display());

    if !exe_path.is_file() {
        return Err(format!(
            "{} not found in {}",
            EXE_NAME,
            latest_path.display()
        ));
    }
    println!("  Exe:  {}\n", exe_path.display());

    if check_only {
        println!("[ --check ] Not launching. Latest client path above.");
        return Ok(());
    }

    println!("Launching Roblox...");
    Command::new(&exe_path)
        .current_dir(&latest_path)
        .spawn()
        .map_err(|e| format!("Failed to launch {}: {}", exe_path.display(), e))?;
    println!("Launched. Exiting.");
    Ok(())
}
