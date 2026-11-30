@echo off
setlocal
cd /d "%~dp0" || exit /b 1
if exist "XA Wallet Generator.exe" goto launch
call "Setup GPU.cmd" --prepare
if errorlevel 1 exit /b %errorlevel%
".gpu-venv\Scripts\python.exe" "1.Build.py" --no-pause
if errorlevel 1 exit /b %errorlevel%
:launch
start "" "%~dp0XA Wallet Generator.exe"
