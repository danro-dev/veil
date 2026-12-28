@echo off
cd /d "%~dp0"
if not exist "target\release\veil.exe" call build.cmd build --release --locked || goto error
start "" "target\release\veil.exe"
exit /b
:error
pause
