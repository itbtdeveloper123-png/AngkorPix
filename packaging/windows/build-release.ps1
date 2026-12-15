<#
.SYNOPSIS
    One-click Commercial GitHub Release packager for AngkorPix.
    Produces:
      1. AngkorPix-Commercial-Setup-v<ver>.exe         (NSIS Commercial-Free Installer)
      2. photocraft-<ver>-windows-x64-portable.zip     (ArtPixels Launcher auto-update package)
      3. SHA256SUMS.txt                                (Verified automatically by ArtPixels Launcher)
      4. RELEASE-NOTES.md                              (Ready to paste into GitHub Releases)
#>
param(
    [switch]$Rebuild,
    [string]$NsisPath = "E:\NSIS\nsis-3.11\makensis.exe"
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path "$PSScriptRoot\..\.."
$CargoToml = Get-Content (Join-Path $RepoRoot "Cargo.toml") -Raw
if ($CargoToml -match 'version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
} else {
    throw "Could not read workspace version from Cargo.toml"
}

Write-Host "=== AngkorPix GitHub Release Packager v$Version ===" -ForegroundColor Cyan

if ($Rebuild) {
    Write-Host "[1/4] Building fast release angkorpix.exe..." -ForegroundColor Yellow
    Get-Process angkorpix -ErrorAction SilentlyContinue | Stop-Process -Force
    $env:PATH = "E:\.cargo\bin;E:\cargo\bin;$env:USERPROFILE\.cargo\bin;$env:PATH"
    $env:CARGO_PROFILE_RELEASE_LTO = "false"
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = "16"
    Push-Location $RepoRoot
    try {
        cargo build --release -p angkorpix
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
    }
}

$ExePath = Join-Path $RepoRoot "target\release\angkorpix.exe"
if (-not (Test-Path $ExePath)) {
    throw "Missing $ExePath. Run with -Rebuild first."
}

$OutDir = Join-Path $RepoRoot "RELEASES\github-v$Version"
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

# 1. Build or copy Commercial NSIS Installer
$InstallerName = "AngkorPix-Commercial-Setup-v$Version.exe"
$InstallerSrc = Join-Path $RepoRoot "RELEASES\$InstallerName"
if ($Rebuild -or -not (Test-Path $InstallerSrc)) {
    if (-not (Test-Path $NsisPath)) { throw "NSIS not found at $NsisPath" }
    Write-Host "[2/4] Compiling NSIS Commercial Installer..." -ForegroundColor Yellow
    & $NsisPath (Join-Path $RepoRoot "packaging\windows\angkorpix.nsi")
    if ($LASTEXITCODE -ne 0) { throw "NSIS compile failed" }
}
Copy-Item $InstallerSrc (Join-Path $OutDir $InstallerName) -Force
if (Test-Path "E:\clone ps\RELEASES") {
    Copy-Item $InstallerSrc "E:\clone ps\RELEASES\$InstallerName" -Force
}

# 2. Build ArtPixels Launcher-compatible Portable Zip (photocraft-<ver>-windows-x64-portable.zip)
Write-Host "[3/4] Creating ArtPixels Launcher portable zip..." -ForegroundColor Yellow
$ZipName = "photocraft-$Version-windows-x64-portable.zip"
$ZipPath = Join-Path $OutDir $ZipName
$Stage = Join-Path $env:TEMP "angkorpix-gh-stage-$Version"
if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage }
New-Item -ItemType Directory -Path $Stage -Force | Out-Null

Copy-Item $ExePath (Join-Path $Stage "angkorpix.exe") -Force
Set-Content (Join-Path $Stage "portable.txt") "AngkorPix portable mode`r`n"
Copy-Item (Join-Path $RepoRoot "packaging\windows\LICENSE-KHMER.txt") (Join-Path $Stage "LICENSE.txt") -Force
foreach ($f in @("LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "ATTRIBUTION.md", "README.md", "setup-ai-directml.cmd", "AngkorPix-Tutorial-Book.pdf")) {
    $p = Join-Path $RepoRoot $f
    if (Test-Path $p) { Copy-Item $p (Join-Path $Stage $f) -Force }
}
foreach ($d in @("assets", "legal")) {
    $p = Join-Path $RepoRoot $d
    if (Test-Path $p) { Copy-Item -Recurse $p (Join-Path $Stage $d) -Force }
}
$StageModels = Join-Path $Stage "models"
New-Item -ItemType Directory -Path $StageModels -Force | Out-Null
foreach ($m in @("birefnet.onnx", "LICENSE-birefnet.txt", "lama.onnx", "README.md")) {
    $p = Join-Path $RepoRoot "models\$m"
    if (Test-Path $p) { Copy-Item $p (Join-Path $StageModels $m) -Force }
}
foreach ($dll in (Get-ChildItem (Join-Path $RepoRoot "models") -Filter "onnxruntime*.dll" -ErrorAction SilentlyContinue)) {
    Copy-Item $dll.FullName (Join-Path $Stage $dll.Name) -Force
}
$StageScripts = Join-Path $Stage "scripts"
New-Item -ItemType Directory -Path $StageScripts -Force | Out-Null
foreach ($s in @("inpaint_infer.py", "rmbg_infer.py")) {
    $p = Join-Path $RepoRoot "scripts\$s"
    if (Test-Path $p) { Copy-Item $p (Join-Path $StageScripts $s) -Force }
}

if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zipStream = [System.IO.File]::Open($ZipPath, [System.IO.FileMode]::Create)
try {
    $archive = [System.IO.Compression.ZipArchive]::new($zipStream, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        $stagePrefix = (Resolve-Path $Stage).Path.TrimEnd('\') + '\'
        Get-ChildItem -Path $Stage -Recurse -File | ForEach-Object {
            $entryName = $_.FullName.Substring($stagePrefix.Length).Replace('\', '/')
            [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $_.FullName, $entryName, [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
        }
    } finally {
        $archive.Dispose()
    }
} finally {
    $zipStream.Dispose()
}
Remove-Item -Recurse -Force $Stage

# 3. Generate SHA256SUMS.txt (lowercase hex + two spaces + filename)
Write-Host "[4/4] Generating SHA256SUMS.txt..." -ForegroundColor Yellow
$SumsPath = Join-Path $OutDir "SHA256SUMS.txt"
$Lines = @()
foreach ($fname in @($InstallerName, $ZipName)) {
    $hash = (Get-FileHash (Join-Path $OutDir $fname) -Algorithm SHA256).Hash.ToLowerInvariant()
    $Lines += "$hash  $fname"
}
[System.IO.File]::WriteAllText($SumsPath, ($Lines -join "`n") + "`n", [System.Text.UTF8Encoding]::new($false))

# Also mirror to the clean unified GitHub Releases folder
$CleanGhDir = "E:\clone ps\GITHUB-RELEASES\AngkorPix-v$Version"
New-Item -ItemType Directory -Path $CleanGhDir -Force | Out-Null
Copy-Item "$OutDir\*" $CleanGhDir -Force

Write-Host "`nDone! GitHub Release bundle ready at: $CleanGhDir" -ForegroundColor Green
Get-ChildItem $OutDir | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}}, LastWriteTime
