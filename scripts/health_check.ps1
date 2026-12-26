param(
    [string]$ApiUrl = "http://127.0.0.1:8000",
    [string]$AnalyticsUrl = "http://127.0.0.1:8100",
    [string]$UiUrl = "http://localhost:4173",
    [switch]$SkipUi
)

$ErrorActionPreference = 'Continue'
$psql = "C:\Program Files\PostgreSQL\18\bin\psql.exe"
if (-not $env:PGPASSWORD) { throw 'Set PGPASSWORD to the postgres password first.' }
$logDir = Join-Path $PSScriptRoot "..\logs"
if (-not (Test-Path $logDir)) { New-Item -ItemType Directory -Force -Path $logDir | Out-Null }
$logFile = Join-Path $logDir ("health_check_{0}.log" -f (Get-Date -Format 'yyyyMMdd'))

$failures = 0
function Check([string]$name, [scriptblock]$test) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    try {
        & $test | Out-Null
        if ($LASTEXITCODE -is [int] -and $LASTEXITCODE -ne 0) { throw "exit code $LASTEXITCODE" }
        $status = "UP"
    } catch {
        $status = "DOWN"
        $script:failures++
    }
    $sw.Stop()
    $line = "[{0}] {1,-22} {2,-4} ({3}ms)" -f (Get-Date -Format s), $name, $status, $sw.ElapsedMilliseconds
    Write-Output $line
    Add-Content -Path $logFile -Value $line
}

Check "PostgreSQL" { & $psql -U postgres -h 127.0.0.1 -d smart_billing -t -A -c "SELECT 1"; if ($LASTEXITCODE -ne 0) { throw } }
Check "Rust API :8000" { Invoke-RestMethod "$ApiUrl/health" -TimeoutSec 5 | Out-String }
Check "Analytics :8100" { Invoke-RestMethod "$AnalyticsUrl/health" -TimeoutSec 5 | Out-String }
if (-not $SkipUi) {
    Check "Admin UI :4173" { (Invoke-WebRequest $UiUrl -UseBasicParsing -TimeoutSec 5).StatusCode }
}

Write-Output "----------------------------------------"
if ($failures -gt 0) {
    Write-Output "RESULT: $failures service(s) DOWN"
    exit 1
}
Write-Output "RESULT: ALL SERVICES HEALTHY"
