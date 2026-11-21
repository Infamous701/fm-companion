<#
.SYNOPSIS
    Capture one simulation checkpoint (SQLite scan + raw 0-100 attributes CSV) for growth research.
.EXAMPLE
    .\research\growth\capture.ps1 00m
    .\research\growth\capture.ps1 06m
#>
param(
    [Parameter(Mandatory = $true, Position = 0)]
    [ValidatePattern('^[a-zA-Z0-9_-]+$')]
    [string]$Label,

    [string]$Save,

    [switch]$Force
)

$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$cli = Join-Path $repoRoot 'target\release\fm-cli.exe'
if (-not (Test-Path $cli)) {
    throw "Release binary not found at $cli. Run 'cargo build --release -p fm-cli' first."
}

$dbPath  = Join-Path $PSScriptRoot "sim-$Label.db"
$rawPath = Join-Path $PSScriptRoot "raw-$Label.csv"

if (-not $Force) {
    if (Test-Path $dbPath)  { throw "$dbPath already exists. Use a new label or pass -Force to overwrite." }
    if (Test-Path $rawPath) { throw "$rawPath already exists. Use a new label or pass -Force to overwrite." }
} else {
    Remove-Item $dbPath, "$dbPath-wal", "$dbPath-shm", $rawPath -ErrorAction SilentlyContinue
}

$layoutsDir = Join-Path $repoRoot 'layouts'

$scanArgs = @('scan', '--layouts', $layoutsDir, '--db', $dbPath)
if ($Save) { $scanArgs += @('--save', $Save) }

Write-Host "==> Scanning game into $dbPath ..." -ForegroundColor Cyan
& $cli @scanArgs
if ($LASTEXITCODE -ne 0) { throw "fm-cli scan failed (exit $LASTEXITCODE)" }

Write-Host "==> Exporting raw 0-100 attributes into $rawPath ..." -ForegroundColor Cyan
& $cli raw-attributes --layouts $layoutsDir --out $rawPath
if ($LASTEXITCODE -ne 0) { throw "fm-cli raw-attributes failed (exit $LASTEXITCODE)" }

Write-Host "`n==> Checkpoint '$Label' captured:" -ForegroundColor Green
& $cli db --db $dbPath --sql "SELECT s.save_name, sc.game_date, sc.player_count, sc.staff_count, sc.club_count, sc.duration_ms FROM scan sc JOIN save s ON s.save_id = sc.save_id ORDER BY sc.scan_id DESC LIMIT 1"

$dbMb  = [math]::Round((Get-Item $dbPath).Length / 1MB, 1)
$rawMb = [math]::Round((Get-Item $rawPath).Length / 1MB, 1)
Write-Host ("Files: sim-{0}.db ({1} MB), raw-{0}.csv ({2} MB)" -f $Label, $dbMb, $rawMb)
