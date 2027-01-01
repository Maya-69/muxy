$ErrorActionPreference = "Stop"
$TargetDir = Join-Path $PSScriptRoot "..\desktop\src-tauri\binaries"
New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$Dest = Join-Path $TargetDir "aria2c-x86_64-pc-windows-msvc.exe"

if (Test-Path $Dest) {
    Write-Host "aria2c sidecar already present: $Dest"
    exit 0
}

$Url = "https://github.com/aria2/aria2/releases/download/release-1.37.0/aria2-1.37.0-win-64bit-build1.zip"
$Zip = Join-Path $env:TEMP "muxy-aria2-win64.zip"
$Ext = Join-Path $env:TEMP "muxy-aria2-win64-ext"

Write-Host "Downloading official aria2 1.37.0 (win-64bit)..."
Invoke-WebRequest -Uri $Url -OutFile $Zip -UseBasicParsing
Remove-Item -Recurse -Force $Ext -ErrorAction SilentlyContinue
Expand-Archive -Path $Zip -DestinationPath $Ext -Force
$Bin = Get-ChildItem -Path $Ext -Filter "aria2c.exe" -Recurse | Select-Object -First 1
if (-not $Bin) { throw "aria2c.exe not found in archive" }
Copy-Item -Path $Bin.FullName -Destination $Dest -Force
Remove-Item -Recurse -Force $Ext, $Zip -ErrorAction SilentlyContinue
Write-Host "Installed aria2c sidecar -> $Dest"
