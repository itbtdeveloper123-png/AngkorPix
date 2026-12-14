# AI Models for AngkorPix (គំរូ AI សម្រាប់ AngkorPix)

ដាក់ File Model AI ទៅក្នុង Folder នេះ៖
- `rmbg_model.onnx` — សម្រាប់កាត់ផ្ទៃខាងក្រោយ (Remove Background)
- `lama.onnx` — សម្រាប់លុបវត្ថុដោយ AI (LaMa Inpainting — **Apache-2.0**, ប្រើ Commercial បាន ១០០%)

## ⚠️ សម្គាល់សំខាន់សម្រាប់ការចែកចាយ Commercial / Production
- **ហាមភ្ជាប់ `RMBG-1.4` ឬ `RMBG-2.0` (Bria AI — `CC-BY-NC-4.0`)** ក្នុង Installer សម្រាប់លក់ Commercial ដោយគ្មានអាជ្ញាប័ណ្ណពាណិជ្ជកម្មពី Bria AI ឡើយ។
- សម្រាប់ Production / Commercial ១០០% ស្របច្បាប់ សូមជ្រើសរើស Model មួយក្នុងចំណោមនេះជា `rmbg_model.onnx`៖
  - **BiRefNet / BiRefNet-lite (`MIT License`)** — គុណភាពកាត់សក់ និងគែមស្អាតខ្ពស់
  - **IS-Net / DIS (`Apache-2.0`)** ឬ **U2-Net (`Apache-2.0`)**
  - ឬប្រើ Cloud AI API ហើយ Build Installer ដោយមិនភ្ជាប់ `rmbg_model.onnx` (`makensis packaging\windows\angkorpix.nsi` ឬ `ISCC /DCOMMERCIAL_BUILD packaging\windows\angkorpix.iss`)។
