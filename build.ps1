param([switch]$Package)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot
if (Test-Path .tools/cargo/bin/cargo.exe) {
    $env:RUSTUP_HOME="$PWD\.tools\rustup"
    $env:CARGO_HOME="$PWD\.tools\cargo"
    $env:Path="$env:CARGO_HOME\bin;$env:Path"
}
cargo build --release --locked -j 3
if ($LASTEXITCODE) { throw 'Rust build failed' }
$name = [string]([char]0xc5d1)+[char]0xc2dc+[char]0xc2a4+'.exe'
Copy-Item -LiteralPath target/release/axis.exe -Destination $name
if ($Package) {
    & .venv/Scripts/python.exe -m PyInstaller --noconfirm --log-level WARN --distpath dist/Axis camera.spec
    if ($LASTEXITCODE) { throw 'Camera packaging failed' }
    Copy-Item -LiteralPath target/release/axis.exe -Destination (Join-Path 'dist/Axis' $name)
}
