# BloxHound

Finds the latest Roblox client in `%LOCALAPPDATA%\Roblox\Versions\version-*` (folders that contain `RobloxPlayerBeta.exe` and/or `RobloxPlayerLauncher.exe`), picks the best by file version then exe/dir timestamps, and launches it. Fallbacks: chosen folder’s Beta → Launcher → `%LOCALAPPDATA%\Roblox\RobloxPlayerLauncher.exe` → `roblox-player:` protocol. Add **bloxhound.exe** to Steam so your shortcut survives Roblox updates.

**Build:** `cargo build --release` → `target\release\bloxhound.exe`  
**Run:** `bloxhound.exe` (launch) | `bloxhound.exe --launcher` (prefer Launcher exe) | `bloxhound.exe --check` (print chosen path, no launch)