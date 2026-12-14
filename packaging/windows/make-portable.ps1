# ==============================================================================
# AngkorPix Portable ZIP Generator for Windows x64
# Packages a completely self-contained, zero-install portable version of AngkorPix.
# ==============================================================================

[CmdletBinding()]
param(
    [string]$Version = "0.27.0",
    [string]$OutputDir = "",
    [string]$ExeSource = ""
)

$ErrorActionPreference = "Stop"

$RepoRoot = (Resolve-Path "$PSScriptRoot\..\..").Path
if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $RepoRoot "RELEASES"
}
if ([string]::IsNullOrWhiteSpace($ExeSource)) {
    $ExeSource = Join-Path $RepoRoot "target\release\angkorpix.exe"
}

Write-Host "====================================================" -ForegroundColor Cyan
Write-Host " AngkorPix Windows x64 Portable Packager (v$Version)" -ForegroundColor Cyan
Write-Host "====================================================" -ForegroundColor Cyan

# Verify Exe Source
if (-not (Test-Path $ExeSource)) {
    # Fallback to photocraft.exe
    $AltExe = Join-Path $RepoRoot "target\release\photocraft.exe"
    if (Test-Path $AltExe) {
        $ExeSource = $AltExe
    } else {
        Write-Error "Release executable not found at '$ExeSource'. Please build release first: cargo build --release -p photocraft --bin angkorpix"
        exit 1
    }
}

$ExeSizeMB = [math]::Round((Get-Item $ExeSource).Length / 1MB, 2)
Write-Host "[1/5] Found binary: $ExeSource ($ExeSizeMB MB)" -ForegroundColor Green

# Ensure Output Directory exists
if (-not (Test-Path $OutputDir)) {
    New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
}

$StageName = "AngkorPix-v$Version-Windows-x64-Portable"
$StageDir = Join-Path $env:TEMP $StageName
if (Test-Path $StageDir) {
    Remove-Item -Recurse -Force $StageDir
}
New-Item -ItemType Directory -Path $StageDir -Force | Out-Null
Write-Host "[2/5] Created clean staging directory: $StageDir" -ForegroundColor Green

# Copy Files to Staging
Write-Host "[3/5] Bundling application assets and runtime..." -ForegroundColor Green

# Main Executable
Copy-Item $ExeSource (Join-Path $StageDir "angkorpix.exe") -Force

# Portable Marker: Forces PhotoCraft to keep all settings/recovery in local folder
$PortableTxt = "$PSScriptRoot\portable.txt"
if (Test-Path $PortableTxt) {
    Copy-Item $PortableTxt (Join-Path $StageDir "portable.txt") -Force
} else {
    Set-Content (Join-Path $StageDir "portable.txt") "PhotoCraft portable mode`r`n"
}

# AI Setup Script
$SetupScript = Join-Path $RepoRoot "setup-ai-directml.cmd"
if (Test-Path $SetupScript) {
    Copy-Item $SetupScript (Join-Path $StageDir "setup-ai-directml.cmd") -Force
}

# Assets folder
$AssetsDir = Join-Path $RepoRoot "assets"
if (Test-Path $AssetsDir) {
    Copy-Item -Recurse $AssetsDir (Join-Path $StageDir "assets") -Force
}

# Required Open-Source Licenses, Attribution & Legal Terms
foreach ($lf in @("LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "ATTRIBUTION.md")) {
    $src = Join-Path $RepoRoot $lf
    if (Test-Path $src) {
        Copy-Item $src (Join-Path $StageDir $lf) -Force
    }
}
$LegalDir = Join-Path $RepoRoot "legal"
if (Test-Path $LegalDir) {
    Copy-Item -Recurse $LegalDir (Join-Path $StageDir "legal") -Force
}

# AI Models & Native ONNX Runtime DLLs (skip duplicates/dev files)
$ModelsDir = Join-Path $RepoRoot "models"
if (Test-Path $ModelsDir) {
    $StageModels = Join-Path $StageDir "models"
    New-Item -ItemType Directory -Path $StageModels -Force | Out-Null
    foreach ($mf in @("birefnet.onnx", "LICENSE-birefnet.txt", "lama.onnx", "README.md")) {
        $src = Join-Path $ModelsDir $mf
        if (Test-Path $src) {
            Copy-Item $src (Join-Path $StageModels $mf) -Force
        }
    }
    Get-ChildItem -Path $ModelsDir -Filter "onnxruntime*.dll" -ErrorAction SilentlyContinue | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $StageDir $_.Name) -Force
    }
    $DmlDll = Join-Path $ModelsDir "DirectML.dll"
    if (Test-Path $DmlDll) {
        Copy-Item $DmlDll (Join-Path $StageDir "DirectML.dll") -Force
    }
}

# Runtime Scripts only (exclude dev/CI scripts and __pycache__)
$ScriptsDir = Join-Path $RepoRoot "scripts"
if (Test-Path $ScriptsDir) {
    $StageScripts = Join-Path $StageDir "scripts"
    New-Item -ItemType Directory -Path $StageScripts -Force | Out-Null
    foreach ($sf in @("rmbg_infer.py", "inpaint_infer.py")) {
        $src = Join-Path $ScriptsDir $sf
        if (Test-Path $src) {
            Copy-Item $src (Join-Path $StageScripts $sf) -Force
        }
    }
}

# Tutorial Book PDF
$BookPdf = Join-Path $RepoRoot "AngkorPix-Tutorial-Book.pdf"
if (Test-Path $BookPdf) {
    Copy-Item $BookPdf (Join-Path $StageDir "AngkorPix-Tutorial-Book.pdf") -Force
}

# Licenses
$LicKhmer = Join-Path $PSScriptRoot "LICENSE-KHMER.txt"
if (Test-Path $LicKhmer) {
    Copy-Item $LicKhmer (Join-Path $StageDir "LICENSE-KHMER.txt") -Force
}
$LicRoot = Join-Path $RepoRoot "LICENSE.txt"
if (Test-Path $LicRoot) {
    Copy-Item $LicRoot (Join-Path $StageDir "LICENSE.txt") -Force
}

# Portable Readme (Khmer & English)
$ReadmeContent = @"
================================================================================
 AngkorPix (អានគរភិក្ស) v$Version - កំណែ Portable មិនបាច់តម្លើង (No Install Required)
================================================================================

របៀបប្រើប្រាស់ (How to run):
1. ពន្លា (Extract) ឯកសារហ្ស៊ីបនេះទៅកាន់ Folder ណាមួយនៅលើកុំព្យូទ័ររបស់អ្នក ឬដាក់ក្នុង Flash Drive (USB)
2. ចុចបើក 'angkorpix.exe' ដើម្បីដំណើរការកម្មវិធីភ្លាមៗ
3. កម្មវិធីនេះដំណើរការជា Portable 100% មិនប៉ះពាល់ដល់ Windows System Registry ឬ Folder AppData ឡើយ

មុខងារពិសេសៗ (Key Features):
- កាត់ផ្ទៃខាងក្រោយដោយ AI (1-Click AI Background Removal)
- ID Photo Studio Grid: បង្កើតរូបថត 4x6, 3x4, 2x3, Passport លើក្រដាស 4R ឬ A4 ដោយស្វ័យប្រវត្តិ
- ជួសជុលរូបថតចាស់ (Restore Old Photo)
- ពណ៌ស្ទូឌីយោខ្មែរ (Khmer Studio Color Presets)
- កាត់ពាក្យខ្មែរ និងគាំទ្រអក្សរខ្មែរគ្រប់យូនីកូដ និង Limon
- មិនទាមទារ Internet (100% Offline Capable)

ប្រសិនបើចង់ប្រើប្រាស់ AI GPU Acceleration (DirectML):
- សូមចុចដំណើរការឯកសារ 'setup-ai-directml.cmd'

រក្សាសិទ្ធិគ្រប់យ៉ាង (All Rights Reserved)
"@
Set-Content -Path (Join-Path $StageDir "README.txt") -Value $ReadmeContent -Encoding UTF8

# Compress Archive
$ZipPath = Join-Path $OutputDir "$StageName.zip"
if (Test-Path $ZipPath) {
    Remove-Item -Force $ZipPath
}

Write-Host "[4/5] Compressing portable ZIP archive to '$ZipPath'..." -ForegroundColor Green
Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $ZipPath -CompressionLevel Optimal

# Cleanup Staging
Remove-Item -Recurse -Force $StageDir

# Checksum & Summary
$ZipItem = Get-Item $ZipPath
$ZipSizeMB = [math]::Round($ZipItem.Length / 1MB, 2)
$Hash = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash

Write-Host "[5/5] Portable ZIP Created Successfully!" -ForegroundColor Cyan
Write-Host "----------------------------------------------------" -ForegroundColor Yellow
Write-Host " File:      $($ZipItem.FullName)" -ForegroundColor Yellow
Write-Host " Size:      $ZipSizeMB MB" -ForegroundColor Yellow
Write-Host " SHA256:    $Hash" -ForegroundColor Yellow
Write-Host "----------------------------------------------------" -ForegroundColor Yellow
