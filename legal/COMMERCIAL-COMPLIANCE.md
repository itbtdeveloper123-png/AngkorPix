# បញ្ជីត្រួតពិនិត្យច្បាប់ និង License មុនចេញលក់ Production (Commercial Compliance Checklist)

ឯកសារនេះជួយធានាថា **AngkorPix** អាចចែកចាយជាផលិតផល **Production / Commercial** (កម្មវិធី Offline ឥតគិតថ្លៃ + លក់សេវា AI API ប្រចាំខែ) ដោយ **ស្របច្បាប់ ១០០%**។

---

## ១. កូដកម្មវិធី និងបណ្ណាល័យ Open-Source (✅ ស្របច្បាប់)
| ផ្នែក | License | ស្ថានភាពសម្រាប់ Commercial | លក្ខខណ្ឌដែលត្រូវបំពេញ |
|---|---|---|---|
| **AngkorPix / PhotoCraft Core** | `MIT OR Apache-2.0` | ✅ អនុញ្ញាត ១០០% | ភ្ជាប់ `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md` ក្នុង Installer |
| **Inter & JetBrains Mono Fonts** | `SIL OFL 1.1` | ✅ អនុញ្ញាត ១០០% | ភ្ជាប់ `OFL-Inter.txt`, `OFL-JetBrainsMono.txt` (មានស្រាប់ក្នុង `assets/fonts/`) |
| **Lucide / Feather Icons** | `ISC / MIT` | ✅ អនុញ្ញាត ១០០% | ភ្ជាប់ `assets/icons/LICENSE-lucide.txt` (មានស្រាប់) |
| **libfacedetection** | `BSD-3-Clause` | ✅ អនុញ្ញាត ១០០% | មានក្នុង `NOTICE` & `ATTRIBUTION.md` |
| **SCOWL Dictionary** | `SCOWL Permissive` | ✅ អនុញ្ញាត ១០០% | ភ្ជាប់ `assets/dict/LICENSE-SCOWL.txt` (មានស្រាប់) |
| **ArtCraft / Storyteller Brand** (`docs/brand/`) | Proprietary Trademark | ❌ **ហាមប្រើ** | **មិនត្រូវ** ដាក់ចូលក្នុង Installer ឬ UI របស់ AngkorPix — ប្រើតែ Logo/ឈ្មោះ **AngkorPix** |

---

## ២. AI Models ក្នុង Folder `models/` (⚠️ ត្រូវពិនិត្យមុនលក់!)
| File | ស្ថានភាពបច្ចុប្បន្ន | ស្ថានភាពសម្រាប់ Commercial | ដំណោះស្រាយមុនចេញ Production |
|---|---|---|---|
| `models/lama.onnx` (88.3 MB) | LaMa Inpainting (`Apache-2.0`) | ✅ **អនុញ្ញាត ១០០%** | អាចភ្ជាប់ក្នុង Installer បានស្របច្បាប់ |
| `models/rmbg_model.onnx` (348.12 MB) | ⚠️ ប្រសិនបើជា **RMBG-1.4 / RMBG-2.0 (Bria AI)** (`CC-BY-NC-4.0`) | ❌ **Non-Commercial!** | **ត្រូវប្តូរ** ទៅប្រើ Model ដែលមាន License Commercial៖<br>1. **BiRefNet / BiRefNet-lite (`MIT`)** — គុណភាពខ្ពស់ស្មើ RMBG-2.0!<br>2. **IS-Net / DIS (`Apache-2.0`)** ឬ **U2-Net (`Apache-2.0`)**<br>3. ឬរត់ Remove BG HD តាម **Cloud API** ហើយដក `rmbg_model.onnx` ចេញពី Commercial Installer (`-DCOMMERCIAL_BUILD` / NSIS)! |
| `models/onnxruntime*.dll` | Microsoft ONNX Runtime (`MIT`) | ✅ **អនុញ្ញាត ១០០%** | អាចភ្ជាប់បានស្របច្បាប់ |

---

## ៣. កម្មវិធីបង្កើត Windows Installer (⚠️ ត្រូវប្រើ Commercial-Safe!)
| ឧបករណ៍ | License | ស្ថានភាពសម្រាប់ Commercial | Script ក្នុង Repo |
|---|---|---|---|
| **Inno Setup 7 (Free edition)** | `Non-commercial use only` | ❌ ត្រូវទិញ Commercial License បើលក់ | `packaging/windows/angkorpix.iss` |
| **NSIS (Nullsoft Scriptable Install System)** | `zlib/libpng` (Open-Source) | ✅ **ឥតគិតថ្លៃ ១០០% សម្រាប់ Commercial** | `packaging/windows/angkorpix.nsi` |
| **WiX Toolset (.msi)** | `MS-RL` (Open-Source) | ✅ **ឥតគិតថ្លៃ ១០០% សម្រាប់ Commercial** | `packaging/windows/photocraft.wxs` |

---

## ៤. បញ្ជីត្រូវធ្វើមុនបើកលក់ផ្លូវការ (Pre-Launch Legal Checklist)
- [x] បង្កើត `legal/TERMS-OF-SERVICE-KH.md` (លក្ខខណ្ឌប្រើប្រាស់ + គម្រោង API ប្រចាំខែ)
- [x] បង្កើត `legal/PRIVACY-POLICY-KH.md` (គោលការណ៍ឯកជនភាព Offline vs Cloud AI)
- [x] កែ `packaging/windows/LICENSE-KHMER.txt` ឱ្យបញ្ជាក់ច្បាស់ពី Open-Source Core + Paid AI API Service + Attribution
- [x] ដាក់ `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md`, `TERMS-OF-SERVICE-KH.md`, `PRIVACY-POLICY-KH.md` ចូលក្នុង Installer
- [x] រៀបចំ `packaging/windows/angkorpix.nsi` (NSIS Commercial-Free Installer)
- [x] **ប្តូរ `models/rmbg_model.onnx` ទៅជា `models/birefnet.onnx` (`BiRefNet_lite`, `MIT`)** + ភ្ជាប់ `models/LICENSE-birefnet.txt`
- [x] ដំឡើង **NSIS 3.11** (`E:\NSIS\nsis-3.11\makensis.exe`) សម្រាប់ Build Installer Commercial (`AngkorPix-Commercial-Setup-v0.27.0.exe`)
- [x] រៀបចំ **Backend API Proxy** (`services/api-proxy/`) + ផ្ទាំង **AI Account & API Key** (`Help ▸ គណនី AI និង API Key…`)
- [ ] Deploy `services/api-proxy` ទៅ Cloudflare Workers + ភ្ជាប់ Domain `api.angkorpix.com`
- [ ] (ណែនាំ) ទិញ **Windows Code Signing Certificate** (`packaging/windows/sign.ps1`) ដើម្បីកុំឱ្យ Windows SmartScreen លោតព្រមាន
