@echo off
cd /d "%~dp0"
if not exist ".venv\Scripts\pythonw.exe" (
    uv venv --python 3.12 || goto error
    uv pip install -r requirements.txt || goto error
)
start "" ".venv\Scripts\pythonw.exe" main.py
exit /b
:error
pause
