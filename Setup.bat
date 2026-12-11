@echo off
setlocal DisableDelayedExpansion
set "OPENSMASH_SETUP_SOURCE=%~f0"
set "OPENSMASH_SETUP_MODS=%~dp0."
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop';try{$s=[IO.File]::ReadAllText($env:OPENSMASH_SETUP_SOURCE);$m='#==OPENSMASH_SETUP_POWERSHELL==#';$at=$s.LastIndexOf($m);if($at -lt 0){throw 'Setup payload missing'};$p=$s.Substring($at+$m.Length).TrimStart();$f=Join-Path ([IO.Path]::GetTempPath()) ('OpenSmash-mod-update-'+[Guid]::NewGuid().ToString('N')+'.ps1');[IO.File]::WriteAllText($f,$p);$q=[char]34;$a='-NoProfile -ExecutionPolicy Bypass -File '+$q+$f+$q+' -ModsRoot '+$q+$env:OPENSMASH_SETUP_MODS+$q;Start-Process -FilePath powershell.exe -ArgumentList $a -WindowStyle Normal}catch{Write-Host $_.Exception.Message;Read-Host 'Press Enter to close';exit 1}"
exit /b
#==OPENSMASH_SETUP_POWERSHELL==#
param([string]$ModsRoot, [switch]$LibraryOnly)
$ErrorActionPreference = 'Stop'
$script:ExpectedRepository = 'https://github.com/KingBobVideos/opensmash-mods.git'

function Install-PortableGit([string]$Destination) {
    if (-not $Destination) { $Destination = Join-Path $env:LOCALAPPDATA 'OpenSmashMods\MinGit-2.56.1.2' }
    $executable = Join-Path $Destination 'cmd\git.exe'
    if (Test-Path -LiteralPath $executable -PathType Leaf) { return $executable }
    if (Test-Path -LiteralPath $Destination) {
        $item = Get-Item -LiteralPath $Destination -Force
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'The portable Git cache must not be a junction or symbolic link.' }
        Assert-NoReparsePoints $Destination
    }
    $download = Join-Path ([IO.Path]::GetTempPath()) ('OpenSmash-MinGit-' + [Guid]::NewGuid().ToString('N') + '.zip')
    $savedProgress = $ProgressPreference
    try {
        Write-Host 'Downloading portable Git (53 MB, one-time setup; no administrator install)...'
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $ProgressPreference = 'SilentlyContinue'
        Invoke-WebRequest -UseBasicParsing -Uri 'https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/MinGit-2.56.1.2-64-bit.zip' -OutFile $download -TimeoutSec 300
        $expected = 'e9a9cad9be796c049d2bf709aadb728d85615011675b8e0c67548bda66f30d28'
        if ((Get-FileHash -LiteralPath $download -Algorithm SHA256).Hash.ToLowerInvariant() -cne $expected) { throw 'The portable Git download failed its integrity check. No mod files were removed.' }
        New-Item -ItemType Directory -Path $Destination -Force | Out-Null
        Expand-Archive -LiteralPath $download -DestinationPath $Destination -Force
        if (-not (Test-Path -LiteralPath $executable -PathType Leaf)) { throw 'Portable Git did not extract correctly. Run setup again.' }
    } finally {
        $ProgressPreference = $savedProgress
        if (Test-Path -LiteralPath $download) { Remove-Item -LiteralPath $download -Force }
    }
    return $executable
}

function Find-GitExecutable {
    $command = Get-Command git.exe -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    $candidates = @(
        (Join-Path $env:ProgramFiles 'Git\cmd\git.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Git\cmd\git.exe'),
        (Join-Path $env:LOCALAPPDATA 'OpenSmashMods\MinGit-2.56.1.2\cmd\git.exe')
    )
    if (Get-Command Get-AppxPackage -ErrorAction SilentlyContinue) {
        foreach ($package in @(Get-AppxPackage -Name '*CodexPrimaryRuntime*' | Sort-Object Version -Descending)) {
            $candidates += Join-Path $package.InstallLocation 'dependencies\native\git\cmd\git.exe'
        }
    }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
    }
    return (Install-PortableGit)
}

function Get-SafeModsDirectory([string]$Directory) {
    if (-not $Directory) { throw 'The mods folder was not supplied.' }
    $item = Get-Item -LiteralPath $Directory -Force
    if (-not $item.PSIsContainer -or $item.Name -ine 'mods') {
        throw 'Update.bat must be inside the OpenSmash folder named mods.'
    }
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'The mods folder must not be a junction or symbolic link.' }
    return [IO.Path]::GetFullPath($item.FullName).TrimEnd('\','/')
}

function Assert-NoReparsePoints([string]$Directory) {
    $link = Get-ChildItem -LiteralPath $Directory -Force -Recurse -ErrorAction Stop |
        Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint } | Select-Object -First 1
    if ($link) { throw "Update stopped before cleanup: a junction or symbolic link exists at $($link.FullName)." }
}

function Normalize-Repository([string]$Repository) {
    return (($Repository.Trim() -replace '^git@github.com:', 'https://github.com/') -replace '\.git/?$', '').TrimEnd('/').ToLowerInvariant()
}

function Invoke-GitCommand([string[]]$GitArguments) {
    & $script:ResolvedGit @GitArguments | ForEach-Object { Write-Host $_ }
    if ($LASTEXITCODE -ne 0) { throw "Git failed (exit $LASTEXITCODE). No further update steps were run." }
}

function Get-GitValue([string[]]$GitArguments) {
    $value = & $script:ResolvedGit @GitArguments
    if ($LASTEXITCODE -ne 0) { throw "Git failed (exit $LASTEXITCODE). No further update steps were run." }
    return ($value -join "`n").Trim()
}

function Sync-ModRepository {
    param([string]$Directory, [string]$GitExecutable, [string]$ExpectedRemote, [scriptblock]$BeforeReset)
    $directoryPath = Get-SafeModsDirectory $Directory
    Assert-NoReparsePoints $directoryPath
    $script:ResolvedGit = $GitExecutable
    Push-Location -LiteralPath $directoryPath
    try {
        $gitDirectory = Join-Path $directoryPath '.git'
        if (-not (Test-Path -LiteralPath $gitDirectory)) {
            Invoke-GitCommand -GitArguments @('init', '-b', 'main')
            Invoke-GitCommand -GitArguments @('config', 'core.autocrlf', 'false')
            Invoke-GitCommand -GitArguments @('config', 'core.longpaths', 'true')
            Invoke-GitCommand -GitArguments @('remote', 'add', 'origin', $ExpectedRemote)
        }
        if (-not (Test-Path -LiteralPath $gitDirectory -PathType Container)) { throw 'A normal .git directory is required; linked worktrees are not updated.' }
        $actualRoot = [IO.Path]::GetFullPath((Get-GitValue -GitArguments @('rev-parse', '--show-toplevel'))).TrimEnd('\','/')
        if ($actualRoot -ine $directoryPath) { throw 'Git is pointing outside this mods folder. Nothing was reset or removed.' }
        $actualRemote = Get-GitValue -GitArguments @('remote', 'get-url', 'origin')
        if ((Normalize-Repository $actualRemote) -cne (Normalize-Repository $ExpectedRemote)) {
            throw 'This folder points to a different repository. Nothing was reset or removed.'
        }
        Write-Host 'Downloading the latest mods from GitHub...'
        Invoke-GitCommand -GitArguments @('fetch', '--prune', 'origin', '+refs/heads/main:refs/remotes/origin/main')
        $targetCommit = Get-GitValue -GitArguments @('rev-parse', '--verify', 'refs/remotes/origin/main^{commit}')
        Assert-NoReparsePoints $directoryPath
        if ($BeforeReset) { & $BeforeReset $directoryPath }
        Write-Host 'Replacing local changes and removing files that are not in GitHub...'
        Invoke-GitCommand -GitArguments @('reset', '--hard', $targetCommit)
        # The root and remote were validated above. .git is retained by Git itself.
        # -x also removes ignored generated cache; OpenSmash recreates it in the apply step.
        # The second -f allows removal of extra downloaded mods that contain their own repository.
        Invoke-GitCommand -GitArguments @('clean', '-ffdx')
        if ((Get-GitValue -GitArguments @('rev-parse', 'HEAD')) -cne $targetCommit) { throw 'The synced commit does not match GitHub.' }
    } finally { Pop-Location }
}

function Stop-ThisOpenSmash([string]$Directory) {
    $installation = Split-Path -Parent $Directory
    $programs = @((Join-Path $installation 'build\ssbu.exe'), (Join-Path $installation 'OpenSmash.exe'))
    foreach ($process in @(Get-Process -Name ssbu,OpenSmash -ErrorAction SilentlyContinue)) {
        $programPath = $null
        try { $programPath = $process.Path } catch { }
        if ($programPath -and ($programs -icontains $programPath)) {
            Write-Host "Closing this installation's $($process.ProcessName)..."
            Stop-Process -Id $process.Id -Force
            Wait-Process -Id $process.Id -Timeout 15 -ErrorAction SilentlyContinue
        }
    }
}

function Apply-OpenSmashMods([string]$Directory) {
    $installation = Split-Path -Parent $Directory
    $python = Join-Path $installation 'deps\python\python.exe'
    $tool = Join-Path $installation 'tools\os_mods.py'
    if (-not (Test-Path -LiteralPath $python) -or -not (Test-Path -LiteralPath $tool)) {
        Write-Host 'The mod files are synced. Place this mods folder inside OpenSmash and apply mods there.'
        return
    }
    Push-Location -LiteralPath $installation
    try {
        foreach ($step in @('apply','build')) {
            Write-Host "OpenSmash: $step..."
            & $python -u $tool $step
            if ($LASTEXITCODE -ne 0) { throw "The files downloaded, but OpenSmash's $step step failed. Run Update.bat again before playing." }
        }
    } finally { Pop-Location }
}

if ($LibraryOnly) { return }
$updateMutex = $null
$hasMutex = $false
$resultCode = 0
try {
    $directoryPath = Get-SafeModsDirectory $ModsRoot
    $digest = [Security.Cryptography.SHA256]::Create()
    try { $id = ([BitConverter]::ToString($digest.ComputeHash([Text.Encoding]::UTF8.GetBytes($directoryPath.ToLowerInvariant())))).Replace('-','').Substring(0,24) } finally { $digest.Dispose() }
    $updateMutex = New-Object Threading.Mutex($false, "Local\OpenSmashModsUpdate_$id")
    $hasMutex = $updateMutex.WaitOne(0)
    if (-not $hasMutex) { throw 'This mods folder is already being updated in another window.' }
    Write-Host 'UPDATE OPENSMASH MODS' -ForegroundColor Cyan
    Write-Host 'Local changes and extra mods will be removed to match GitHub. Leave this window open.'
    Write-Host 'The game and launcher from this installation will close before files are replaced.'
    $gitExecutable = Find-GitExecutable
    Sync-ModRepository -Directory $directoryPath -GitExecutable $gitExecutable -ExpectedRemote $script:ExpectedRepository -BeforeReset { param($folder) Stop-ThisOpenSmash $folder }
    Apply-OpenSmashMods $directoryPath
    Write-Host 'Update complete.' -ForegroundColor Green
} catch {
    $resultCode = 1
    Write-Host "Update stopped: $($_.Exception.Message)" -ForegroundColor Red
} finally {
    if ($hasMutex) { $updateMutex.ReleaseMutex() }
    if ($updateMutex) { $updateMutex.Dispose() }
    # Only remove our copied temporary runner, never the checked-in source.
    if ($PSCommandPath) {
        $runner = [IO.Path]::GetFullPath($PSCommandPath)
        $tempDirectory = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\','/')
        if ((Split-Path -Parent $runner) -ieq $tempDirectory -and (Split-Path -Leaf $runner) -like 'OpenSmash-mod-update-*.ps1') {
            Remove-Item -LiteralPath $runner -Force -ErrorAction SilentlyContinue
        }
    }
    Read-Host 'Press Enter to close' | Out-Null
}
exit $resultCode
