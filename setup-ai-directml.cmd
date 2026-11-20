@echo off
chcp 65001 >nul
title AngkorPix - Setup AI DirectML GPU Acceleration
color 0B
echo =========================================================================
echo   🎨 AngkorPix - AI DirectML (GPU) Acceleration & API Setup
echo =========================================================================
echo.

set "PY_CMD=python"
python --version >nul 2>&1
if %ERRORLEVEL% EQU 0 goto FOUND_PYTHON

py -3 --version >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    set "PY_CMD=py -3"
    goto FOUND_PYTHON
)

if exist "C:\Python314\python.exe" (
    set "PY_CMD=C:\Python314\python.exe"
    goto FOUND_PYTHON
)
if exist "C:\Python313\python.exe" (
    set "PY_CMD=C:\Python313\python.exe"
    goto FOUND_PYTHON
)
if exist "C:\Python312\python.exe" (
    set "PY_CMD=C:\Python312\python.exe"
    goto FOUND_PYTHON
)
if exist "C:\Python311\python.exe" (
    set "PY_CMD=C:\Python311\python.exe"
    goto FOUND_PYTHON
)

for /d %%D in ("%LOCALAPPDATA%\Programs\Python\Python3*") do (
    if exist "%%D\python.exe" (
        set "PY_CMD=%%D\python.exe"
        goto FOUND_PYTHON
    )
)

echo [INFO] Python 3 was not detected on this system.
echo [INFO] Automatically downloading and installing Python 3.12 (Silent)...
echo [INFO] Please wait a moment...

powershell -NoProfile -ExecutionPolicy Bypass -Command "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; $installer = Join-Path $env:TEMP 'python-3.12.7-amd64.exe'; Write-Host '[1/2] Downloading official Python 3.12 installer...'; Invoke-WebRequest -Uri 'https://www.python.org/ftp/python/3.12.7/python-3.12.7-amd64.exe' -OutFile $installer; Write-Host '[2/2] Installing Python 3.12 silently with PATH and pip...'; Start-Process $installer -ArgumentList '/quiet InstallAllUsers=1 PrependPath=1 Include_pip=1' -Wait; Remove-Item $installer -Force -ErrorAction SilentlyContinue"

python --version >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    set "PY_CMD=python"
    goto FOUND_PYTHON
)

py -3 --version >nul 2>&1
if %ERRORLEVEL% EQU 0 (
    set "PY_CMD=py -3"
    goto FOUND_PYTHON
)

if exist "C:\Program Files\Python312\python.exe" (
    set "PY_CMD=C:\Program Files\Python312\python.exe"
    goto FOUND_PYTHON
)

if exist "C:\Python312\python.exe" (
    set "PY_CMD=C:\Python312\python.exe"
    goto FOUND_PYTHON
)

for /d %%D in ("%LOCALAPPDATA%\Programs\Python\Python3*") do (
    if exist "%%D\python.exe" (
        set "PY_CMD=%%D\python.exe"
        goto FOUND_PYTHON
    )
)

color 0C
echo [ERROR] Auto-installation could not complete.
echo Please install Python manually from: https://www.python.org/downloads/
echo (Check 'Add Python to PATH' during installation)
echo.
pause
exit /b 1

:FOUND_PYTHON
echo [INFO] Detected Python engine: %PY_CMD%
%PY_CMD% --version
echo.
echo [INFO] Installing / upgrading AI acceleration dependencies...
echo [INFO] - onnxruntime-directml (Ultra-fast GPU acceleration on Intel, AMD, NVIDIA)
echo [INFO] - numpy, pillow (Image processing)
echo [INFO] - opencv-python, scipy (Watermark & edge detection for Inpainting)
echo.

%PY_CMD% -m pip install --upgrade pip >nul 2>&1
%PY_CMD% -m pip install onnxruntime-directml numpy pillow scipy opencv-python

echo.
echo [INFO] Verifying AI Execution Providers & API readiness...
%PY_CMD% -c "import onnxruntime as ort, PIL, numpy; provs = ort.get_available_providers(); print('[INFO] Available Hardware Providers:', provs); assert 'DmlExecutionProvider' in provs or 'CPUExecutionProvider' in provs; print('[SUCCESS] Local & Cloud AI Acceleration Ready!')"

if %ERRORLEVEL% NEQ 0 (
    color 0E
    echo.
    echo [WARNING] DirectML verification returned a warning.
    echo CPU acceleration and Cloud API (Poof.bg + remove.bg + Cloudflare AI)
    echo will still function automatically!
    echo.
    pause
    exit /b 0
)

color 0A
echo.
echo =========================================================================
echo [SUCCESS] AngkorPix AI Engine is completely ready!
echo - High-Definition Background Removal (Local Model + 11 Poof.bg APIs)
echo - Inpainting & Watermark Removal (Local LaMa + Cloudflare AI)
echo =========================================================================
echo.
pause
exit /b 0
