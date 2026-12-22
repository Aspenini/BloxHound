set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

# Link the C runtime statically so users don't need the Visual C++ Redistributable.
export RUSTFLAGS := "-C target-feature=+crt-static"

target := "x86_64-pc-windows-msvc"
version := `(cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json).packages[0].version`
zip := "target/dist/bloxhound-v" + version + "-" + target + ".zip"

# Build the release zip in target/dist
build:
    cargo build --release --locked --target {{target}}
    New-Item -ItemType Directory -Force target/dist | Out-Null
    Compress-Archive -Force -Path target/{{target}}/release/bloxhound.exe, README.md -DestinationPath {{zip}}
    @Write-Host "Created {{zip}}"
