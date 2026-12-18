# Buduje wersję release i pakuje ją do dist\notatnik-<wersja>-windows-x86_64.zip
# Uruchom w PowerShell, w katalogu głównym projektu:  .\scripts\package-windows.ps1
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$wersja = (Select-String -Path "Cargo.toml" -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches.Groups[1].Value
$nazwa = "notatnik-$wersja-windows-x86_64"
$katalog = "dist\$nazwa"

cargo build --release --bins
if ($LASTEXITCODE -ne 0) { throw "cargo build nie powiódł się" }

if (Test-Path $katalog) { Remove-Item $katalog -Recurse -Force }
New-Item -ItemType Directory -Path $katalog -Force | Out-Null
Copy-Item "target\release\notatnik-gui.exe" $katalog
Copy-Item "target\release\notatnik.exe" $katalog
Copy-Item "README.md" $katalog

$zip = "dist\$nazwa.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path $katalog -DestinationPath $zip
Write-Host "Gotowe: $zip"
