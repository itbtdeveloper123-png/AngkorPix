# AngkorPix Cloud AI Backend Proxy (Cloudflare Workers + D1)

Server នេះសម្រាប់ **លក់សេវាកម្ម AI API ប្រចាំខែ** ដោយលាក់ Master API Key ទាំងអស់លើ Server និងគ្រប់គ្រង Credit / ថ្ងៃផុតកំណត់របស់អតិថិជនម្នាក់ៗតាម `akp_live_...` API Key។

## របៀប Deploy ឡើង Production (ឥតគិតថ្លៃ 100,000 Requests/ថ្ងៃលើ Cloudflare Free Tier)

### ១. បង្កើត Database D1
```bash
cd services/api-proxy
npx wrangler login
npx wrangler d1 create angkorpix-billing
```
ចម្លង `database_id` ដែលទទួលបានទៅដាក់ក្នុង `wrangler.toml` ត្រង់ `REPLACE_WITH_YOUR_D1_DATABASE_ID` រួចបង្កើតតារាង៖
```bash
npx wrangler d1 execute angkorpix-billing --remote --file=schema.sql
```

### ២. កំណត់ Secret លើ Server (កុំដាក់ក្នុងកូដ!)
```bash
npx wrangler secret put ADMIN_SECRET
npx wrangler secret put REMOVEBG_API_KEY
```

### ៣. Deploy ឡើងអ៊ីនធឺណិត
```bash
npx wrangler deploy
```
បន្ទាប់មកភ្ជាប់ Custom Domain ដូចជា `https://api.angkorpix.com`។

### ៤. បង្កើត API Key ប្រចាំខែជូនអតិថិជន (ឬភ្ជាប់ជាមួយ ABA PayWay / KHQR Webhook)
```bash
curl -X POST https://api.angkorpix.com/v1/admin/keys \
  -H "Content-Type: application/json" \
  -H "X-Admin-Secret: YOUR_ADMIN_SECRET" \
  -d '{"email":"customer@example.com","plan":"pro","credits":200,"daysValid":30}'
```
អតិថិជនយក `akp_live_...` ដែលទទួលបានទៅបញ្ចូលក្នុង AngkorPix ត្រង់ **ជំនួយ (Help) ▸ គណនី AI & API Key…** ហើយចុច **ផ្ទៀងផ្ទាត់ & រក្សាទុក**!
