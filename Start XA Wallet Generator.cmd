@echo off
setlocal
set "XA_LAUNCH_DIR=%~dp0"
set "XA_NO_PAUSE="
if /i "%~1"=="--no-pause" set "XA_NO_PAUSE=1"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -Command "try { & (Join-Path $env:XA_LAUNCH_DIR 'FirstBuild.ps1') -NoPause:([bool]$env:XA_NO_PAUSE); exit $LASTEXITCODE } catch { $msg = $_.Exception.Message; $path = Join-Path $env:TEMP ('XA-Wallet-Generator-bootstrap-' + [guid]::NewGuid() + '.log'); [IO.File]::WriteAllText($path,$msg); [Console]::Error.WriteLine($msg + [Environment]::NewLine + 'Crash log: ' + $path); if (!$env:XA_NO_PAUSE -and ![Console]::IsInputRedirected -and ![Console]::IsOutputRedirected) { [Console]::Write('Press Enter to exit...'); [void][Console]::ReadLine() }; exit 1 }"
exit /b %errorlevel%
