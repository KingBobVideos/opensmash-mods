$ErrorActionPreference='Stop'
$base=(Resolve-Path "$PSScriptRoot/../../../../Tools/Rust").Path
$os=Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'OpenSmash'
$env:RUSTUP_HOME="$base/rustup"
$env:CARGO_HOME="$base/cargo"
$env:CARGO_NET_OFFLINE="true"
$env:CARGO_TARGET_DIR="$base/BuildCache/plugins"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER="$os/deps/llvm/bin/lld-link.exe"
$env:LIB="$os/deps/msvc/VC/Tools/MSVC/14.52.37025/lib/x64;$os/deps/msvc/Windows Kits/10/Lib/10.0.26100.0/um/x64;$os/deps/msvc/Windows Kits/10/Lib/10.0.26100.0/ucrt/x64"
$env:PATH="$base/cargo/bin;$base/rustup/toolchains/stable-x86_64-pc-windows-msvc/bin;$os/deps/llvm/bin;$env:PATH"
Push-Location -LiteralPath $PSScriptRoot
try {
 & "$base/cargo/bin/cargo-skyline.exe" skyline build --release
 if ($LASTEXITCODE -ne 0) {throw "Skyline build failed"}
 $binary="$env:CARGO_TARGET_DIR/aarch64-skyline-switch/release/libelephant_attacks.nro"
 if (-not (Test-Path -LiteralPath $binary)) {throw "Missing release"}
 Copy-Item -LiteralPath $binary -Destination "$PSScriptRoot/elephant_attacks.nro"
 Get-FileHash -LiteralPath "$PSScriptRoot/elephant_attacks.nro"
} finally {Pop-Location}
