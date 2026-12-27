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
$env:PATH="$base/rustup/toolchains/stable-x86_64-pc-windows-msvc/bin;$env:PATH"
$python="$HOME/.cache/codex-runtimes/codex-primary-runtime/dependencies/python/python.exe"
if (-not (Test-Path -LiteralPath $python)) {$python="python"}
& $python "$PSScriptRoot/verify.py"
if ($LASTEXITCODE -ne 0){throw "Callback checks failed"}

& rustc --edition=2021 --test -C linker=lld-link.exe "$PSScriptRoot/src/flight_steps.rs" -o "$env:CARGO_TARGET_DIR/elephant_flight_checks.exe"
if ($LASTEXITCODE -ne 0){throw "Flight tests did not compile"}
& "$env:CARGO_TARGET_DIR/elephant_flight_checks.exe"
if ($LASTEXITCODE -ne 0){throw "Flight tests failed"}
