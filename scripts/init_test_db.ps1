# ============================================================================
# S-Mart ERP - Create the integration-test database and apply every migration.
# Idempotent. Superuser credentials come from the local backup scripts.
# ============================================================================

$ErrorActionPreference = "Stop"
$psql = "C:\Program Files\PostgreSQL\18\bin\psql.exe"
$schemaDir = Join-Path $PSScriptRoot "..\services\rust_api\schema"
$testDb = "smart_billing_test"

if (-not (Test-Path $psql)) { throw "psql not found at $psql" }
if (-not (Test-Path (Join-Path $schemaDir "001_initial.sql"))) {
    throw "Schema folder not found at $schemaDir"
}

$env:PGPASSWORD = "root"

# 1. Create the test database (owned by the app user so migrations run as smart_billing).
& $psql -U postgres -h 127.0.0.1 -p 5432 -d postgres -tAc "CREATE DATABASE $testDb OWNER smart_billing" *> $null
if ($LASTEXITCODE -ne 0) {
    Write-Host "Database $testDb already exists - re-applying migrations"
} else {
    Write-Host "Created database $testDb"
}

# 2. Apply migrations in order, exactly like production bootstrap.
$env:PGPASSWORD = "smart_billing"
foreach ($file in (Get-ChildItem -LiteralPath $schemaDir -Filter "*.sql" | Sort-Object Name)) {
    Write-Host "Applying $($file.Name) ..."
    & $psql -U smart_billing -h 127.0.0.1 -p 5432 -d $testDb -v ON_ERROR_STOP=1 -f $file.FullName
    if ($LASTEXITCODE -ne 0) { throw "Migration failed: $($file.Name)" }
}

Write-Host "Test database ready: $testDb"