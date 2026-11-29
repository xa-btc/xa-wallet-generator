@echo off
cd /d "%~dp0"
if not exist "XA Wallet Generator.exe" (
    python "1.Build.py" --no-pause
    if errorlevel 1 exit /b 1
)
start "" "%~dp0XA Wallet Generator.exe"
