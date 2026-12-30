@echo off
cd /d "%~dp0"
if exist "veil.exe" (
  start "" "veil.exe" --restore-taskbar
) else (
  start "" "target\release\veil.exe" --restore-taskbar
)
