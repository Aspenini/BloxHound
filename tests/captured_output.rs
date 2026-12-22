//! Runs the real binary against a stand-in client.
#![cfg(windows)]

use std::process::Command;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

const STOP_FILE: &str = "BLOXHOUND_TEST_STOP_FILE";

/// Capturing BloxHound's output must not wait for the client it launched to close.
///
/// This test executable doubles as the client: when `STOP_FILE` is set, it stays open until that
/// file appears, or for 10 seconds.
#[test]
fn captured_output_ends_while_client_is_running() {
    if let Some(stop) = env::var_os(STOP_FILE) {
        let start = Instant::now();
        while !fs::exists(&stop).unwrap() && start.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(20));
        }
        return;
    }

    let root = env::temp_dir().join(format!("bloxhound-capture-{}", std::process::id()));
    let folder = root.join("Roblox\\Versions\\version-test");
    let stop = root.join("stop");
    fs::create_dir_all(&folder).unwrap();
    fs::copy(
        env::current_exe().unwrap(),
        folder.join("RobloxPlayerBeta.exe"),
    )
    .unwrap();

    let start = Instant::now();
    let output = Command::new(env!("CARGO_BIN_EXE_bloxhound"))
        .env("LOCALAPPDATA", &root)
        .env(STOP_FILE, &stop)
        .output()
        .unwrap();
    let elapsed = start.elapsed();

    // Close the client, then clean up once Windows lets go of its executable.
    fs::write(&stop, "").unwrap();
    for _ in 0..100 {
        if fs::remove_dir_all(folder.parent().unwrap()).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = fs::remove_dir_all(&root);

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("Launched: "), "{stdout}");
    assert!(elapsed < Duration::from_secs(5), "blocked for {elapsed:?}");
}
