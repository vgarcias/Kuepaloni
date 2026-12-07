# Genera el paquete portable de Kuepaloni:
#   dist\Kuepaloni-<version>-portable-win-x64\   (Kuepaloni.exe, LEEME.txt, LICENSE.txt)
#   dist\Kuepaloni-<version>-portable-win-x64.zip
#
# Uso:  powershell -ExecutionPolicy Bypass -File empaquetar.ps1

$ErrorActionPreference = 'Stop'

$root = $PSScriptRoot
$app = Join-Path $root 'app'

$match = Select-String -Path (Join-Path $app 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $match) { throw 'No hay "version" en app\Cargo.toml' }
$version = $match.Matches[0].Groups[1].Value

$name = "Kuepaloni-$version-portable-win-x64"
$dist = Join-Path $root 'dist'
$stage = Join-Path $dist $name
$zip = Join-Path $dist "$name.zip"

Push-Location $app
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build: error $LASTEXITCODE" }
}
finally {
    Pop-Location
}

if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
if (Test-Path $zip) { Remove-Item $zip -Force }
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item (Join-Path $app 'target\release\kuepaloni.exe') (Join-Path $stage 'Kuepaloni.exe')
Copy-Item (Join-Path $root 'portable\LEEME.txt') (Join-Path $stage 'LEEME.txt')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $stage 'LICENSE.txt')

Add-Type -AssemblyName System.IO.Compression.FileSystem
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $stage, $zip, [System.IO.Compression.CompressionLevel]::Optimal, $true)

$exe = Get-Item (Join-Path $stage 'Kuepaloni.exe')
$zipItem = Get-Item $zip
Write-Host ''
Write-Host "Portable listo (Kuepaloni $version)"
Write-Host ("  {0}  ({1:N1} MB)" -f $exe.FullName, ($exe.Length / 1MB))
Write-Host ("  {0}  ({1:N1} MB)" -f $zipItem.FullName, ($zipItem.Length / 1MB))
Write-Host ("  SHA256 del zip: {0}" -f (Get-FileHash $zip -Algorithm SHA256).Hash)
