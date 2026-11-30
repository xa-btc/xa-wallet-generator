@echo off
setlocal
cd /d "%~dp0" || exit /b 1
set "venv_python=.gpu-venv\Scripts\python.exe"
if exist "%venv_python%" goto dependencies
py -3.12 -V >nul 2>&1
if not errorlevel 1 goto python312
py -3 -V >nul 2>&1
if not errorlevel 1 goto pylauncher
python -V >nul 2>&1
if not errorlevel 1 goto pythonpath
echo Install Python 3.12 with the Windows py launcher, then run this command again. 1>&2
exit /b 1

:python312
py -3.12 -m venv .gpu-venv
goto check_venv
:pylauncher
py -3 -m venv .gpu-venv
goto check_venv
:pythonpath
python -m venv .gpu-venv
:check_venv
if errorlevel 1 exit /b %errorlevel%

:dependencies
"%venv_python%" -m pip install -r "engine\gpu\requirements.txt"
if errorlevel 1 exit /b %errorlevel%
if /i "%~1"=="--prepare" exit /b 0
"%venv_python%" "engine\gpu\engine.py" --devices
set "result=%errorlevel%"
pause
exit /b %result%
