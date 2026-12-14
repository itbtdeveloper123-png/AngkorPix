; Inno Setup Script for AngkorPix
; Native Pro Image Editor & Photoshop Alternative (Creative Suite by ArtPixels)

#define MyAppName "AngkorPix"
#define MyAppVersion "0.27.0"
#define MyAppPublisher "ArtPixels / IT BT"
#define MyAppURL "https://github.com/itbtdeveloper123-png/AngkorPix"
#define MyAppExeName "angkorpix.exe"

[Setup]
AppId={{C8A53B2F-93E1-42D0-9154-A61427D6F39A}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile=LICENSE-KHMER.rtf
OutputDir=..\..\RELEASES
OutputBaseFilename=AngkorPix-Setup-v{#MyAppVersion}
SetupIconFile=..\..\assets\app-icon\photocraft.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes
DisableProgramGroupPage=auto
CloseApplications=force
PrivilegesRequired=admin

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "assoc_angkorpix"; Description: "Associate .angkorpix files (AngkorPix Native Project)"; GroupDescription: "File associations:"
Name: "assoc_psd"; Description: "Set as default for .psd files (Photoshop Documents)"; GroupDescription: "File associations:"; Flags: unchecked
Name: "assoc_pcraft"; Description: "Set as default for .pcraft files (Legacy Project Format)"; GroupDescription: "File associations:"; Flags: unchecked
Name: "context_menu"; Description: "Add 'Open with AngkorPix' to Windows Explorer right-click menu for images"; GroupDescription: "Windows integration:"

[Files]
; Main Executable (Release build with embedded icon)
Source: "..\..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

; Assets (Icons, fonts, dictionaries)
Source: "..\..\assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs

; Runtime Inference Scripts only (excludes dev/CI tests and __pycache__)
Source: "..\..\scripts\rmbg_infer.py"; DestDir: "{app}\scripts"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\scripts\inpaint_infer.py"; DestDir: "{app}\scripts"; Flags: ignoreversion skipifsourcedoesntexist

; Local AI Models & Native Rust ONNX Runtime DLLs (DirectML/CPU, zero Python required)
; NOTE: For commercial builds (/DCOMMERCIAL_BUILD), omit rmbg_model.onnx unless replaced with
;       a commercial-licensed model (e.g. BiRefNet MIT or IS-Net/U2-Net Apache-2.0).
#ifndef COMMERCIAL_BUILD
Source: "..\..\models\rmbg_model.onnx"; DestDir: "{app}\models"; Flags: ignoreversion skipifsourcedoesntexist
#endif
Source: "..\..\models\lama.onnx"; DestDir: "{app}\models"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\models\README.md"; DestDir: "{app}\models"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\models\onnxruntime*.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\..\models\DirectML.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

; AI Setup, Documentation & Required Open-Source / Legal Notices (MIT, Apache-2.0, NOTICE, ATTRIBUTION)
Source: "..\..\setup-ai-directml.cmd"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion isreadme
Source: "..\..\AngkorPix-Tutorial-Book.pdf"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "LICENSE-KHMER.txt"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\ATTRIBUTION.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\legal\*"; DestDir: "{app}\legal"; Flags: ignoreversion recursesubdirs createallsubdirs skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\AngkorPix Tutorial Book"; Filename: "{app}\AngkorPix-Tutorial-Book.pdf"
Name: "{group}\Setup AI GPU Acceleration"; Filename: "{app}\setup-ai-directml.cmd"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon; IconFilename: "{app}\{#MyAppExeName}"

[Registry]
; App Paths (allows running angkorpix.exe from Run/Start/ShellExecute)
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#MyAppExeName}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"

; ProgIDs (always created so Open With and Default Apps always work)
Root: HKA; Subkey: "Software\Classes\AngkorPix.Project"; ValueType: string; ValueName: ""; ValueData: "AngkorPix Native Project"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\AngkorPix.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Classes\AngkorPix.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

Root: HKA; Subkey: "Software\Classes\AngkorPix.Psd"; ValueType: string; ValueName: ""; ValueData: "Photoshop Image Document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\AngkorPix.Psd\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Classes\AngkorPix.Psd\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

Root: HKA; Subkey: "Software\Classes\AngkorPix.LegacyProject"; ValueType: string; ValueName: ""; ValueData: "PhotoCraft Project"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\AngkorPix.LegacyProject\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Classes\AngkorPix.LegacyProject\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

Root: HKA; Subkey: "Software\Classes\AngkorPix.Image"; ValueType: string; ValueName: ""; ValueData: "AngkorPix Image Document"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\AngkorPix.Image\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Classes\AngkorPix.Image\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""

; Optional default file associations
Root: HKA; Subkey: "Software\Classes\.angkorpix"; ValueType: string; ValueName: ""; ValueData: "AngkorPix.Project"; Flags: uninsdeletevalue; Tasks: assoc_angkorpix
Root: HKA; Subkey: "Software\Classes\.psd"; ValueType: string; ValueName: ""; ValueData: "AngkorPix.Psd"; Flags: uninsdeletevalue; Tasks: assoc_psd
Root: HKA; Subkey: "Software\Classes\.pcraft"; ValueType: string; ValueName: ""; ValueData: "AngkorPix.LegacyProject"; Flags: uninsdeletevalue; Tasks: assoc_pcraft

; Register AngkorPix in Windows "Applications" (enables "Open With" in Explorer, Telegram, Chrome, etc.)
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\shell\open"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#MyAppName}"
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".angkorpix"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".pcraft"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".psd"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".psb"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".png"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".jpg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".jpeg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".jpe"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".jfif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".webp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".bmp"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".dib"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".gif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".tif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".tiff"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".tga"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".ico"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".svg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".pdf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".raw"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".dng"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".cr2"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".cr3"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".nef"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".arw"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".orf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".raf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".rw2"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".pef"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".exr"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".hdr"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".avif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".heic"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".heif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".ora"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".kra"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".xcf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".pdn"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#MyAppExeName}\SupportedTypes"; ValueType: string; ValueName: ".afphoto"; ValueData: ""

; Register OpenWithProgids so image files list AngkorPix directly in Windows & third-party "Open With" menus
Root: HKA; Subkey: "Software\Classes\.angkorpix\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Project"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.pcraft\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.LegacyProject"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.psd\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Psd"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.psb\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Psd"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.png\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.jpg\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.jpeg\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.webp\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.bmp\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.gif\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.tif\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.tiff\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.tga\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.ico\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.svg\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.dng\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.raw\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.exr\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.hdr\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.ora\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.kra\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.xcf\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.heic\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.avif\OpenWithProgids"; ValueType: none; ValueName: "AngkorPix.Image"; Flags: uninsdeletevalue

; Windows 10/11 RegisteredApplications & Capabilities (Settings > Default Apps & Modern Open With)
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#MyAppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Native Pro Image Editor & Photoshop Alternative"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".angkorpix"; ValueData: "AngkorPix.Project"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pcraft"; ValueData: "AngkorPix.LegacyProject"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".psd"; ValueData: "AngkorPix.Psd"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".psb"; ValueData: "AngkorPix.Psd"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".png"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".jpg"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".jpeg"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".webp"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".bmp"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".gif"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".tif"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".tiff"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".tga"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ico"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".svg"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".dng"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".raw"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".exr"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".hdr"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ora"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".kra"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xcf"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".heic"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\ArtPixels\AngkorPix\Capabilities\FileAssociations"; ValueType: string; ValueName: ".avif"; ValueData: "AngkorPix.Image"
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "AngkorPix"; ValueData: "Software\ArtPixels\AngkorPix\Capabilities"; Flags: uninsdeletevalue

; Windows Explorer right-click menu ("Open with AngkorPix" for image files and PSD/PSB)
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\image\shell\OpenWithAngkorPix"; ValueType: string; ValueName: ""; ValueData: "Open with AngkorPix"; Flags: uninsdeletekey; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\image\shell\OpenWithAngkorPix"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\image\shell\OpenWithAngkorPix\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.psd\shell\OpenWithAngkorPix"; ValueType: string; ValueName: ""; ValueData: "Open with AngkorPix"; Flags: uninsdeletekey; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.psd\shell\OpenWithAngkorPix"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.psd\shell\OpenWithAngkorPix\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.psb\shell\OpenWithAngkorPix"; ValueType: string; ValueName: ""; ValueData: "Open with AngkorPix"; Flags: uninsdeletekey; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.psb\shell\OpenWithAngkorPix"; ValueType: string; ValueName: "Icon"; ValueData: """{app}\{#MyAppExeName}"",0"; Tasks: context_menu
Root: HKA; Subkey: "Software\Classes\SystemFileAssociations\.psb\shell\OpenWithAngkorPix\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: context_menu

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[InstallDelete]
Type: files; Name: "{app}\{#MyAppExeName}"

[Code]
function KillAngkorPix(): Boolean;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{cmd}'), '/c taskkill /F /IM angkorpix.exe /T', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(800);
  Result := True;
end;

function InitializeSetup(): Boolean;
begin
  KillAngkorPix();
  Result := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  KillAngkorPix();
  Result := '';
end;
