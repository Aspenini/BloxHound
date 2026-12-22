# BloxHound

Finds the latest Roblox client and launches it. Add **bloxhound.exe** to Steam so your shortcut survives Roblox updates.

## Usage

| Command | What it does |
| --- | --- |
| `bloxhound.exe` | Launch the latest client |
| `bloxhound.exe --check` | Print the chosen client without launching it |
| `bloxhound.exe --launcher` | Prefer `RobloxPlayerLauncher.exe`, if the chosen folder has one (recent Roblox versions don't include it) |
| `bloxhound.exe --help` | List the options |

## How it chooses

BloxHound looks in `%LOCALAPPDATA%\Roblox\Versions\version-*` for folders that contain `RobloxPlayerBeta.exe` and/or `RobloxPlayerLauncher.exe`. Folders with `RobloxPlayerBeta.exe` come first, then the highest file version, then the newest exe and folder timestamps.

It then tries each of these until one starts:

1. `RobloxPlayerBeta.exe` in the chosen folder
2. `RobloxPlayerLauncher.exe` in the chosen folder
3. `%LOCALAPPDATA%\Roblox\RobloxPlayerLauncher.exe`
4. The `roblox-player:` protocol

If no folder qualifies, it goes straight to step 3.

## Build

`cargo build --release` creates `target\release\bloxhound.exe`.
