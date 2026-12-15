; AngkorPix Commercial-Safe Windows Installer Script (NSIS)
; NSIS is open-source (zlib/libpng license) and 100% free for commercial distribution.
;
; Build command (after `winget install NSIS.NSIS`):
;   makensis packaging\windows\angkorpix.nsi
;
; Optional: pass `/DINCLUDE_RMBG` ONLY if `models\rmbg_model.onnx` is a commercial-licensed
;           model (such as BiRefNet MIT or IS-Net/U2-Net Apache-2.0 — NOT Bria RMBG NC).

!include "MUI2.nsh"
!include "x64.nsh"

!define APP_NAME "AngkorPix"
!define APP_VERSION "0.27.1"
!define APP_PUBLISHER "ArtPixels / IT BT"
!define APP_URL "https://github.com/itbtdeveloper123-png/AngkorPix"
!define APP_EXE "angkorpix.exe"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "..\..\RELEASES\AngkorPix-Commercial-Setup-v${APP_VERSION}.exe"
InstallDir "$PROGRAMFILES64\${APP_NAME}"
InstallDirRegKey HKLM "Software\${APP_NAME}" "InstallDir"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
Unicode true

!define MUI_ICON "..\..\assets\app-icon\photocraft.ico"
!define MUI_UNICON "..\..\assets\app-icon\photocraft.ico"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "LICENSE-KHMER.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "AngkorPix Core" SecCore
  SectionIn RO
  ; Close any running instance before overwriting angkorpix.exe
  nsExec::ExecToStack 'taskkill /F /IM ${APP_EXE}'
  Pop $0
  Pop $1
  Sleep 400
  SetOutPath "$INSTDIR"

  ; Main executable
  File "..\..\target\release\${APP_EXE}"

  ; Required Open-Source & Legal Notices (MIT, Apache-2.0, NOTICE, ATTRIBUTION, Terms/Privacy)
  File /oname=LICENSE.txt "LICENSE-KHMER.txt"
  File "..\..\LICENSE-MIT"
  File "..\..\LICENSE-APACHE"
  File "..\..\NOTICE"
  File "..\..\ATTRIBUTION.md"
  File "..\..\README.md"
  File /nonfatal "..\..\AngkorPix-Tutorial-Book.pdf"
  File /nonfatal "..\..\setup-ai-directml.cmd"

  ; Legal docs (Terms of Service & Privacy Policy)
  SetOutPath "$INSTDIR\legal"
  File /nonfatal "..\..\legal\*.md"

  ; Assets (icons, fonts, dictionaries — all MIT / ISC / OFL / SCOWL)
  SetOutPath "$INSTDIR\assets"
  File /r "..\..\assets\*.*"

  ; Commercial-safe AI runtime DLLs (Microsoft ONNX Runtime — MIT)
  SetOutPath "$INSTDIR"
  File /nonfatal "..\..\models\onnxruntime*.dll"
  File /nonfatal "..\..\models\DirectML.dll"

  ; Commercial-safe local AI models (BiRefNet_lite — MIT, LaMa — Apache-2.0)
  SetOutPath "$INSTDIR\models"
  File /nonfatal "..\..\models\birefnet.onnx"
  File /nonfatal "..\..\models\LICENSE-birefnet.txt"
  File /nonfatal "..\..\models\lama.onnx"
  File /nonfatal "..\..\models\README.md"

  ; Runtime inference helper scripts
  SetOutPath "$INSTDIR\scripts"
  File /nonfatal "..\..\scripts\inpaint_infer.py"
  File /nonfatal "..\..\scripts\rmbg_infer.py"

  ; Start Menu & Desktop shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}"

  ; Registry & Uninstaller
  WriteRegStr HKLM "Software\${APP_NAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKLM "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APP_NAME}"
  RMDir /r "$INSTDIR\assets"
  RMDir /r "$INSTDIR\legal"
  RMDir /r "$INSTDIR\models"
  RMDir /r "$INSTDIR\scripts"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\LICENSE-MIT"
  Delete "$INSTDIR\LICENSE-APACHE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\ATTRIBUTION.md"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\AngkorPix-Tutorial-Book.pdf"
  Delete "$INSTDIR\setup-ai-directml.cmd"
  Delete "$INSTDIR\onnxruntime*.dll"
  Delete "$INSTDIR\DirectML.dll"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\${APP_NAME}"
  DeleteRegKey HKLM "${UNINSTALL_KEY}"
SectionEnd
