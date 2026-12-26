param(
    [int]$RetentionDays = 14,
    [string]$BackupDir = (Join-Path $PSScriptRoot "..\backups")
)

$ErrorActionPreference = 'Stop'
$pgDump = "C:\Program Files\PostgreSQL\18\bin\pg_dump.exe"

if (-not (Test-Path $BackupDir)) { New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null }

$timestamp = Get-Date -Format 'yyyyMMdd_HHmmss'
$target = Join-Path $BackupDir "smart_billing_$timestamp.dump"

if (-not $env:PGPASSWORD) { throw 'Set PGPASSWORD to the postgres password first.' }
& $pgDump -U postgres -h 127.0.0.1 -d smart_billing -Fc -f $target
if ($LASTEXITCODE -ne 0) { throw "pg_dump failed with exit code $LASTEXITCODE" }

$size = (Get-Item $target).Length
Write-Output "[$(Get-Date -Format s)] Backup OK: $target ($size bytes)"

$pruned = Get-ChildItem $BackupDir -Filter 'smart_billing_*.dump' |
    Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-$RetentionDays) }
foreach ($f in $pruned) {
    Remove-Item $f.FullName -Force
    Write-Output "[$(Get-Date -Format s)] Pruned old backup: $($f.Name)"
}
Write-Output "[$(Get-Date -Format s)] Retention: keeping backups newer than $RetentionDays days"
