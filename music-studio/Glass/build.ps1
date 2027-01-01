param([switch]$Test)
$ErrorActionPreference="Stop"
Set-Location $PSScriptRoot
$env:CARGO_HOME=(Resolve-Path ../../music-rust/.cargo-local).Path
$env:Path="$(Resolve-Path ../../music-rust/.rustup/toolchains/*/bin);$env:CARGO_HOME\bin;$env:Path"
$env:RUSTFLAGS="-C dlltool=llvm-dlltool.exe"
$env:CARGO_TARGET_DIR="$PWD/target"
$flags=@("-C","linker=rust-lld.exe","-C","linker-flavor=ld.lld")
if($Test){
cargo rustc --offline --release --bin music-glass -- --test @flags
if($LASTEXITCODE){exit $LASTEXITCODE}
& .\target\release\music-glass.exe
exit $LASTEXITCODE
}
cargo rustc --offline --release --bin music-glass -- @flags
if($LASTEXITCODE){exit $LASTEXITCODE}
Copy-Item target/release/music-glass.exe . -Force
