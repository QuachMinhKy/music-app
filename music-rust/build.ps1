$ErrorActionPreference="Stop"
Set-Location $PSScriptRoot
if (Test-Path .rustup/toolchains/*/bin/rustc.exe) {
    $env:RUSTUP_HOME="$PWD\.rustup"
    $env:CARGO_HOME="$PWD\.cargo-local"
    $env:Path="$(Resolve-Path .rustup/toolchains/*/bin);$env:CARGO_HOME\bin;$env:Path"
    if (!(Test-Path .cargo-local/bin/llvm-dlltool.exe)) {
        Copy-Item .rustup/toolchains/*/lib/rustlib/x86_64-pc-windows-gnu/bin/llvm-ar.exe .cargo-local/bin/llvm-dlltool.exe
    }
    $env:RUSTFLAGS="-C dlltool=llvm-dlltool.exe"
    New-Item -ItemType Directory -Force target/native | Out-Null
    Copy-Item .cargo-local/registry/src/*/winapi-*/lib/libwinapi_shcore-api-ms-win-shcore-scaling-l1-1-1.a target/native/libwinapi_shcore.a
    Copy-Item .cargo-local/registry/src/*/winapi-*/lib/libwinapi_imm32.a target/native/libimm32.a
}
cargo fmt
if (Test-Path .rustup/toolchains/*/bin/rustc.exe) {
    # Use the same linker for the test binary and the player.
    $messages = cargo rustc --bin music --locked --release --message-format=json-render-diagnostics -- --test -C linker=rust-lld.exe -C linker-flavor=ld.lld
    if ($LASTEXITCODE) {exit $LASTEXITCODE}
    $binary = $messages | ConvertFrom-Json | Where-Object { $_.executable -and $_.target.name -eq "music" } | Select-Object -ExpandProperty executable -Last 1
    if (!$binary) {throw "No test executable from Cargo"}
    & $binary
} else {
    cargo test --locked --release
}
if ($LASTEXITCODE) {exit $LASTEXITCODE}
if (Test-Path .rustup/toolchains/*/bin/rustc.exe) {
    cargo rustc --locked --release --bin music -- -C linker=rust-lld.exe -C linker-flavor=ld.lld
} else {
    cargo build --locked --release
}
if ($LASTEXITCODE) {exit $LASTEXITCODE}
.\target\release\music.exe --check
if ($LASTEXITCODE) {exit $LASTEXITCODE}
Get-ChildItem target/music.old.*.exe -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
try {
    Copy-Item target/release/music.exe music.exe -Force -ErrorAction Stop
} catch {
    Move-Item music.exe "target/music.old.$([guid]::NewGuid().ToString('N')).exe" -Force
    Copy-Item target/release/music.exe music.exe -Force
}

