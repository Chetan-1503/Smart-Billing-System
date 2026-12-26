param(
    [string]$BackupFile = ""
)

$ErrorActionPreference = 'Stop'
$psql = "C:\Program Files\PostgreSQL\18\bin\psql.exe"
$pgRestore = "C:\Program Files\PostgreSQL\18\bin\pg_restore.exe"
$BackupDir = Join-Path $PSScriptRoot "..\backups"
$DrillDb = "smart_billing_restore_drill"

if (-not $env:PGPASSWORD) { throw 'Set PGPASSWORD to the postgres password first.' }

if ($BackupFile -eq "") {
    $latest = Get-ChildItem $BackupDir -Filter 'smart_billing_*.dump' -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (-not $latest) { throw "No backup files found in $BackupDir — run backup_db.ps1 first" }
    $BackupFile = $latest.FullName
}
Write-Output "[DRILL] Using backup: $BackupFile"

& $psql -U postgres -h 127.0.0.1 -d postgres -c "DROP DATABASE IF EXISTS $DrillDb;" | Out-Null
& $psql -U postgres -h 127.0.0.1 -d postgres -c "CREATE DATABASE ${DrillDb};" | Out-Null
if ($LASTEXITCODE -ne 0) { throw "Failed to create drill database" }

try {
    & $pgRestore -U postgres -h 127.0.0.1 -d $DrillDb --no-owner -v $BackupFile 2>&1 |
        Where-Object { $_ -match 'error' } |
        ForEach-Object { Write-Warning $_ }

    $tables = @('users', 'products', 'sales', 'sale_items', 'payments', 'suppliers', 'purchases', 'audit_logs')
    $failures = 0
    Write-Output "[DRILL] Row counts (drill vs live):"
    foreach ($t in $tables) {
        $drill = (& $psql -U postgres -h 127.0.0.1 -d $DrillDb -t -A -c "SELECT COUNT(*) FROM $t").Trim()
        $live = (& $psql -U postgres -h 127.0.0.1 -d smart_billing -t -A -c "SELECT COUNT(*) FROM $t").Trim()
        $ok = if ([int]$live -eq 0) { $true } else { [int64]$drill -ge [math]::Floor([int64]$live * 0.95) }
        $status = if ($ok) { 'OK' } else { $failures++; 'MISMATCH' }
        Write-Output ("[DRILL]   {0,-12} drill={1,-6} live={2,-6} {3}" -f $t, $drill, $live, $status)
    }

    if ($failures -gt 0) {
        Write-Output "[DRILL] RESULT: FAILED ($failures table mismatches)"
    } else {
        Write-Output "[DRILL] RESULT: PASSED — restore is viable"
    }
}
finally {
    & $psql -U postgres -h 127.0.0.1 -d postgres -c "DROP DATABASE IF EXISTS $DrillDb;" | Out-Null
    Write-Output "[DRILL] Dropped drill database"
}
