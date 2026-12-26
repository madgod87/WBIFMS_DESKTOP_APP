# Builds WBIFMS Desktop Full Installer (.exe) + Lightweight Update Package (.exe)
# Prerequisite: Inno Setup 6 (install once via: winget install JRSoftware.InnoSetup)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root

Write-Host "1/4 Running frontend tests & Vite production build..." -ForegroundColor Cyan
npm test
if ($LASTEXITCODE -ne 0) { throw "Frontend tests failed" }
npm run build
if ($LASTEXITCODE -ne 0) { throw "Frontend build failed" }

Write-Host "2/4 Building release wbifms-desktop.exe..." -ForegroundColor Cyan
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build --release --bin wbifms-desktop --manifest-path "$Root\server\Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw "Rust release build failed" }

Copy-Item "$Root\server\target\release\wbifms-desktop.exe" "$Root\portable\windows\wbifms-desktop.exe" -Force

$Iscc = @(
  (Get-Command iscc -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -ErrorAction SilentlyContinue),
  "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
  "C:\Program Files\Inno Setup 6\ISCC.exe",
  "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1

if (-not $Iscc) {
  Write-Host "`nInno Setup 6 (ISCC.exe) is not installed yet." -ForegroundColor Yellow
  Write-Host "Install it with:  winget install --id JRSoftware.InnoSetup" -ForegroundColor Yellow
  Write-Host "Then re-run:      powershell -ExecutionPolicy Bypass -File .\installer\build_installer.ps1" -ForegroundColor Yellow
  Pop-Location
  exit 1
}

Write-Host "3/4 Building Full Setup Installer..." -ForegroundColor Cyan
& $Iscc "$Root\installer\wbifms_setup.iss"

Write-Host "4/4 Building Lightweight Update Package..." -ForegroundColor Cyan
& $Iscc "$Root\installer\wbifms_update.iss"

Write-Host "`nDone! Installers created inside installer\output\" -ForegroundColor Green
Get-ChildItem "$Root\installer\output\*.exe" | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
Pop-Location
