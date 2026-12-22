//! BloxHound — finds latest Roblox client in AppData Versions and launches it.
//! Add this .exe to Steam instead of the direct Roblox path so shortcuts survive client updates.

mod constants;
mod folder;
mod launch;
mod pe_version;
mod scan;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use constants::{BETA_EXE, LAUNCHER_EXE, ROBLOX_VERSIONS};
use folder::{VersionFolder, format_time};
use launch::launch_client;
use pe_version::format_version;
use scan::find_candidates;

const USAGE: &str = "\
Finds the latest Roblox client and launches it.

Usage: bloxhound [OPTIONS]

Options:
  -c, --check     Print the chosen client without launching it
      --launcher  Prefer RobloxPlayerLauncher.exe, if the chosen folder has one
  -h, --help      Print this help
  -V, --version   Print the version";

#[derive(Debug, Default, PartialEq)]
struct Options {
    check: bool,
    launcher_first: bool,
    help: bool,
    version: bool,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        for arg in args {
            match arg.as_str() {
                "-c" | "--check" => options.check = true,
                "--launcher" => options.launcher_first = true,
                "-h" | "--help" => options.help = true,
                "-V" | "--version" => options.version = true,
                _ => return Err(format!("unknown option '{arg}'")),
            }
        }
        Ok(options)
    }
}

fn main() -> ExitCode {
    let args = env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned());
    let options = match Options::parse(args) {
        Ok(options) => options,
        Err(e) => {
            eprintln!("BloxHound error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    if options.help {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if options.version {
        println!("bloxhound {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    match run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("BloxHound error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(options: &Options) -> Result<(), String> {
    println!("BloxHound");
    println!("=========\n");

    let local_app_data = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .ok_or("LOCALAPPDATA not set (not running on Windows?)")?;

    let candidates = match scan(&local_app_data.join(ROBLOX_VERSIONS)) {
        Ok(candidates) => candidates,
        Err(e) if options.check => return Err(e),
        Err(e) => {
            // Roblox may still be installed elsewhere, so let the fallbacks have a go.
            println!("{e}\n");
            Vec::new()
        }
    };

    let chosen = candidates.first();
    if let Some(chosen) = chosen {
        print_chosen(chosen);
        if options.launcher_first && chosen.launcher.is_none() {
            println!("Note: --launcher has no effect here; this folder has no {LAUNCHER_EXE}.\n");
        }
    }

    if options.check {
        println!("[ --check ] Not launching.");
        return Ok(());
    }

    launch_client(chosen, &local_app_data, options.launcher_first)
}

/// Find and list the candidates, best first. Finding none is an error.
fn scan(versions_dir: &Path) -> Result<Vec<VersionFolder>, String> {
    println!("Scanning: {}\n", versions_dir.display());
    let candidates = find_candidates(versions_dir)
        .map_err(|e| format!("Cannot read {}: {e}", versions_dir.display()))?;
    if candidates.is_empty() {
        return Err(format!(
            "No version-* folders with {BETA_EXE} and/or {LAUNCHER_EXE} found in {}",
            versions_dir.display()
        ));
    }

    println!("Candidates, best first:");
    for c in &candidates {
        println!(
            "  - {}  ver {}  dir {}",
            c.name(),
            format_version(c.version()),
            format_time(c.dir_modified)
        );
    }
    println!();
    Ok(candidates)
}

fn print_chosen(chosen: &VersionFolder) {
    println!("Chosen: {}", chosen.name());
    for exe in [&chosen.beta, &chosen.launcher].into_iter().flatten() {
        println!(
            "  {} (ver {})",
            exe.path.display(),
            format_version(exe.version)
        );
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn parses_known_options() {
        assert_eq!(parse(&[]), Ok(Options::default()));
        let expected = Options {
            check: true,
            launcher_first: true,
            ..Options::default()
        };
        assert_eq!(parse(&["-c", "--launcher"]), Ok(expected));
    }

    #[test]
    fn rejects_unknown_options() {
        assert!(parse(&["--chek"]).is_err());
    }
}
