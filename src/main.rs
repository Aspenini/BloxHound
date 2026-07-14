//! BloxHound — finds latest Roblox client in AppData Versions and launches it.
//! Add this .exe to Steam instead of the direct Roblox path so shortcuts survive client updates.

mod constants;
mod folder;
mod launch;
mod pe_version;
mod scan;

use std::env;

use constants::{BETA_EXE, LAUNCHER_EXE};
use folder::format_time;
use launch::launch_client;
use pe_version::{format_version, get_file_version};
use scan::{find_candidates, sort_candidates, versions_dir};

fn main() {
    let args: Vec<String> = env::args().collect();
    let check = args.iter().any(|a| a == "--check" || a == "-c");
    let launcher_first = args.iter().any(|a| a == "--launcher");
    if let Err(e) = run(check, launcher_first) {
        eprintln!("BloxHound error: {}", e);
        std::process::exit(1);
    }
}

fn run(check_only: bool, launcher_first: bool) -> Result<(), String> {
    println!("BloxHound");
    println!("=========\n");

    let local_app_data = env::var("LOCALAPPDATA")
        .map_err(|_| "LOCALAPPDATA not set (not running on Windows?)".to_string())?;
    let versions_dir = versions_dir(&local_app_data);

    println!("Scanning: {}", versions_dir.display());
    if !versions_dir.is_dir() {
        return Err(format!(
            "Roblox Versions folder not found: {}",
            versions_dir.display()
        ));
    }
    println!("  -> Found.\n");

    let mut candidates = find_candidates(&versions_dir)?;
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
        println!(
            "  - {}  ver {}  dir {}",
            c.name(),
            format_version(c.version_for_sort()),
            format_time(c.dir_modified)
        );
    }

    sort_candidates(&mut candidates);

    let chosen = &candidates[0];
    println!("\nChosen: {}", chosen.name());
    println!("  Path: {}", chosen.path.display());
    if let Some(ref p) = chosen.beta {
        println!(
            "  {} (ver {})",
            p.display(),
            format_version(get_file_version(p))
        );
    }
    if let Some(ref p) = chosen.launcher {
        println!(
            "  {} (ver {})",
            p.display(),
            format_version(get_file_version(p))
        );
    }
    println!();

    if check_only {
        println!("[ --check ] Not launching.");
        return Ok(());
    }

    launch_client(chosen, &local_app_data, launcher_first)
}
