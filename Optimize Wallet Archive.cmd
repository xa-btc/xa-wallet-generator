@echo off
cd /d "%~dp0"
"wallet-runtime\node.exe" --no-warnings wallet-runtime\optimize.mjs
set "archive_result=%errorlevel%"
pause
exit /b %archive_result%
