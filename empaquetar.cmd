@echo off
setlocal
cd /d "%~dp0"
rem Se compila aparte: la copia de target\release puede estar abierta.
set "CARGO_TARGET_DIR=%CD%\target\paquete"
set "OUT=%CD%\target\entrega"
for /f "tokens=3 delims= " %%v in ('findstr /b /c:"version = " Cargo.toml') do set "VERSION=%%~v"
if not defined VERSION goto error
call "%~dp0build.cmd" build --release --locked %* || goto error
if not exist "%OUT%\partes" mkdir "%OUT%\partes"
copy /y "%CARGO_TARGET_DIR%\release\veil.exe" "%OUT%\partes\" >nul || goto error
copy /y "%CARGO_TARGET_DIR%\release\veil-scene.exe" "%OUT%\partes\" >nul || goto error
copy /y "Restore taskbar.cmd" "%OUT%\partes\" >nul || goto error
copy /y "Restaurar barra.cmd" "%OUT%\partes\" >nul || goto error
copy /y "docs\HELP.md" "%OUT%\partes\Help.md" >nul || goto error
copy /y "docs\AYUDA.md" "%OUT%\partes\Ayuda.md" >nul || goto error
rem El instalador lleva adentro lo que se acaba de copiar.
call "%~dp0build.cmd" build --release --locked --features instalador --bin veil-instalar %* || goto error
copy /y "%CARGO_TARGET_DIR%\release\veil-instalar.exe" "%OUT%\VEIL-%VERSION%.exe" >nul || goto error
if not exist "%OUT%\VEIL" mkdir "%OUT%\VEIL"
copy /y "%OUT%\partes\*" "%OUT%\VEIL\" >nul || goto error
type nul > "%OUT%\VEIL\portable.txt"
if exist "%OUT%\VEIL-%VERSION%-portable.zip" del "%OUT%\VEIL-%VERSION%-portable.zip"
"%SystemRoot%\System32\tar.exe" -a -c -f "%OUT%\VEIL-%VERSION%-portable.zip" -C "%OUT%" VEIL || goto error
powershell -NoProfile -Command "$ErrorActionPreference = 'Stop'; $sha = [Security.Cryptography.SHA256]::Create(); $sums = [IO.Directory]::GetFiles('%OUT%', 'VEIL-%VERSION%*') | ForEach-Object { [BitConverter]::ToString($sha.ComputeHash([IO.File]::ReadAllBytes($_))).Replace('-', '').ToLower() + '  ' + [IO.Path]::GetFileName($_) }; [IO.File]::WriteAllText('%OUT%\SHA256.txt', ($sums -join [char]10) + [char]10)" || goto error
echo.
echo Listo en %OUT%
type "%OUT%\SHA256.txt"
exit /b 0
:error
echo No se pudo empaquetar.
exit /b 1
