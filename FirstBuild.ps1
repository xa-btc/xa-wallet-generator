param([switch]$NoPause)

$interactiveConsole = -not ([Console]::IsInputRedirected -or [Console]::IsOutputRedirected)
$runId = (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + "-$PID"
$logDir = Join-Path $PSScriptRoot 'logs'
$logPath = Join-Path $logDir "launcher-$runId.log"

function Write-LaunchLine([string]$message, [string]$color = '') {
    Add-Content -LiteralPath $logPath -Value $message -Encoding UTF8 -ErrorAction Stop
    if ($interactiveConsole -and $color -eq 'Orange') {
        Write-Host ("{0}[38;5;208m{1}{0}[0m" -f [char]27, $message)
    } elseif ($interactiveConsole -and $color) {
        Write-Host $message -ForegroundColor $color
    } else {
        Write-Host $message
    }
}

$result = 1
$completed = $false
$stage = 'Launcher initialization'
try {
    Set-Location -LiteralPath $PSScriptRoot -ErrorAction Stop
    [void][IO.Directory]::CreateDirectory($logDir)
    Write-LaunchLine "Launcher log: $logPath"
    $exe = Join-Path $PSScriptRoot 'XA Wallet Generator.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) {
        $stage = 'Python dependency setup'
        Write-LaunchLine 'Preparing Python dependencies.' Blue
        & '.\Setup GPU.cmd' --prepare 2>&1 | ForEach-Object { Write-LaunchLine "$_" }
        $result = $LASTEXITCODE
        if ($result -ne 0) { throw 'Dependency setup did not finish.' }

        $stage = 'Rust build and packaging'
        Write-LaunchLine 'Building the application.' Blue
        & '.\.gpu-venv\Scripts\python.exe' -u '1.Build.py' --no-pause 2>&1 | ForEach-Object { Write-LaunchLine "$_" }
        $result = $LASTEXITCODE
        if ($result -ne 0) { throw 'Build did not finish.' }
        Write-LaunchLine 'Build succeeded.' Green
    }

    $stage = 'Application'
    $result = 1
    Write-LaunchLine 'Starting XA Wallet Generator. This console stays open until the app exits.' Blue
    & $exe 2>&1 | ForEach-Object { Write-LaunchLine "$_" }
    $result = $LASTEXITCODE
    if ($result -ne 0) { throw 'XA Wallet Generator exited unexpectedly.' }
    Write-LaunchLine 'XA Wallet Generator closed successfully.' Green
    $completed = $true
} catch {
    if ($result -eq 0) { $result = 1 }
    $failure = $_.Exception.Message
} finally {
    if (-not $completed) {
        if (-not $failure -or $result -in 130, -1073741510) {
            $result = 130
            $failure = 'Cancelled.'
        }
        $color = if ($result -eq 130) { 'Orange' } else { 'Red' }
        $summary = "$stage stopped (exit $result). $failure"
        $crashPath = Join-Path $logDir "crash-$runId.log"
        try {
            Write-LaunchLine $summary $color
            Copy-Item -LiteralPath $logPath -Destination $crashPath -ErrorAction Stop
        } catch {
            $crashPath = Join-Path ([IO.Path]::GetTempPath()) "XA-Wallet-Generator-crash-$runId.log"
            [IO.File]::WriteAllText($crashPath, "$summary`r`nLauncher log error: $($_.Exception.Message)")
            Write-Host $summary
        }
        Write-Host "Crash log: $crashPath"
    }
    if ($interactiveConsole -and -not $NoPause) {
        Write-Host 'Press Enter to exit...' -NoNewline
        [void][Console]::ReadLine()
    }
}
exit $result
