@echo off
setlocal
cd /d "%~dp0"
if not defined VCToolsInstallDir for /d %%d in ("%ProgramFiles(x86)%\Microsoft Visual Studio\18\BuildTools\VC\Tools\MSVC\*") do if exist "%%d\bin\Hostx64\x64\link.exe" call :msvc "%%d"
if not defined VCToolsInstallDir (
  for /f "usebackq tokens=*" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do call "%%i\VC\Auxiliary\Build\vcvars64.bat"
)
if exist target\sdk\c\um\x64\kernel32.lib set "LIB=%CD%\target\sdk\c\um\x64;%CD%\target\sdk\c\ucrt\x64;%LIB%"
cargo %*
exit /b %errorlevel%
:msvc
set "VCToolsInstallDir=%~1"
set "PATH=%~1\bin\Hostx64\x64;%PATH%"
set "LIB=%~1\lib\x64;%LIB%"
exit /b
