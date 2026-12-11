@echo off
setlocal
if not exist "%~dp0.updater\Update.ps1" (
  echo The updater file is missing: .updater\Update.ps1
  pause
  exit /b 1
)
set "UPDATE_RUNNER=%TEMP%\OpenSmash-mod-update-%RANDOM%-%RANDOM%.ps1"
copy /y "%~dp0.updater\Update.ps1" "%UPDATE_RUNNER%" >nul
if errorlevel 1 exit /b 1
start "Update OpenSmash mods" powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%UPDATE_RUNNER%" -ModsRoot "%~dp0."
