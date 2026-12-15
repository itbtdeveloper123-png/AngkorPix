# ការណែនាំចេញ Version ថ្មី និង GitHub Releases (AngkorPix & ArtPixels Launcher)

ប្រព័ន្ធនេះជួយឱ្យអ្នកប្រើប្រាស់អាច **ទាញយកពី GitHub Releases** និង **អាប់ដេតដោយស្វ័យប្រវត្តិ (1-click Auto-Update)** តាមរយៈ **ArtPixels Launcher (`artpixels.exe`)**។

---

## ១. របៀបដាក់លេខ Version (Semantic Versioning)
- `v0.27.0` → `v0.27.1` : ជួសជុល Bug តូចៗ (Patch)
- `v0.27.0` → `v0.28.0` : បន្ថែមមុខងារថ្មី (Minor)
- `v1.0.0` : ចេញ Production ផ្លូវការ (Major)

---

## ២. របៀបចេញ Release ថ្មីសម្រាប់ **AngkorPix** (`itbtdeveloper123-png/AngkorPix`)
1. ប្តូរលេខ `version` ក្នុង `Cargo.toml` និង `packaging/windows/angkorpix.nsi` (ឧ. `0.27.0` → `0.28.0`)។
2. រត់ Script វេចខ្ចប់តែ ១ បន្ទាត់៖
   ```powershell
   powershell -ExecutionPolicy Bypass -File packaging\windows\build-release.ps1 -Rebuild
   ```
   វានឹងបង្កើតឯកសារ ៣ ក្នុង `RELEASES\github-v<version>\`៖
   - `AngkorPix-Commercial-Setup-v<version>.exe` (សម្រាប់អ្នកទាញយកផ្ទាល់ពី Browser)
   - `photocraft-<version>-windows-x64-portable.zip` (សម្រាប់ **ArtPixels Launcher** អាប់ដេតអូតូ!)
   - `SHA256SUMS.txt` (សម្រាប់ផ្ទៀងផ្ទាត់សុវត្ថិភាព File)
3. បង្កើត Git Tag និង Push៖
   ```powershell
   git tag -a v0.27.0 -m "AngkorPix v0.27.0"
   git push origin AngkorPix --tags
   ```
4. ចូល https://github.com/itbtdeveloper123-png/AngkorPix/releases/new → ជ្រើស Tag `v0.27.0` → អូសទម្លាក់ File ទាំង ៣ ពី `RELEASES\github-v0.27.0\` → ចុច **Publish release**!

---

## ៣. របៀបចេញ Release ថ្មីសម្រាប់ **ArtPixels Launcher** (`itbtdeveloper123-png/ArtPixels`)
1. រត់ Script វេចខ្ចប់តែ ១ បន្ទាត់៖
   ```powershell
   powershell -ExecutionPolicy Bypass -File launcher\packaging\windows\build-release.ps1
   ```
   *(បន្ថែម `-Rebuild` បើបានកែកូដ Launcher)*
   វានឹងបង្កើតឯកសារ ៣ ក្នុង `launcher\RELEASES\github-v<version>\`៖
   - `ArtPixels-Launcher-Setup-v<version>.exe` (NSIS Commercial-Free Installer)
   - `artcraft-launcher-<version>-windows-x64-portable.zip` (សម្រាប់ Launcher អាប់ដេតខ្លួនឯងអូតូ!)
   - `SHA256SUMS.txt`
2. ចូល https://github.com/itbtdeveloper123-png/ArtPixels/releases/new → ជ្រើស Tag `v0.10.0` → អូសទម្លាក់ File ទាំង ៣ → ចុច **Publish release**!
