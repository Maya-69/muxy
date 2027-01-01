$ErrorActionPreference = "Stop"
$TargetDir = Join-Path $PSScriptRoot "..\desktop\src-tauri\binaries"
New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
$Dest = Join-Path $TargetDir "mpv-x86_64-pc-windows-msvc.exe"

if (Test-Path $Dest) {
    Write-Host "mpv sidecar already present: $Dest"
    exit 0
}

$Tag = "20261210"
$ArchiveName = "mpv-x86_64-20261210-git-afd386480c.7z"
$Url = "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/$Tag/$ArchiveName"
$Archive = Join-Path $env:TEMP "muxy-mpv-win64.7z"
$Ext = Join-Path $env:TEMP "muxy-mpv-win64-ext"

Write-Host "Downloading official mpv ($Tag win64)..."
Invoke-WebRequest -Uri $Url -OutFile $Archive -UseBasicParsing
Remove-Item -Recurse -Force $Ext -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Ext | Out-Null

# Windows 10/11 includes bsdtar with .7z support; fallback to 7z if available
if (Get-Command tar -ErrorAction SilentlyContinue) {
    tar -xf $Archive -C $Ext
} elseif (Get-Command 7z -ErrorAction SilentlyContinue) {
    7z x $Archive "-o$Ext" -y | Out-Null
} else {
    throw "Neither tar nor 7z found to extract $ArchiveName"
}

$Bin = Get-ChildItem -Path $Ext -Filter "mpv.exe" -Recurse | Select-Object -First 1
if (-not $Bin) { throw "mpv.exe not found in archive" }
Copy-Item -Path $Bin.FullName -Destination $Dest -Force
Remove-Item -Recurse -Force $Ext, $Archive -ErrorAction SilentlyContinue
Write-Host "Installed mpv sidecar -> $Dest"
