/**
 * AngkorPix Cloud AI Backend Proxy + Telegram Payment Bot (Cloudflare Workers + D1 + Workers AI)
 *
 * Plans:
 *   - free:     10 credits / 30 days ($0)
 *   - standard: 200 credits / 30 days ($3/month)
 *   - pro:      500 credits / 30 days ($10/month)
 *
 * Flow:
 *   1. User clicks Subscribe in AngkorPix -> opens Telegram Bot (?start=plan_standard | plan_pro)
 *   2. Bot sends KHQR / ABA QR Code + Order ID -> User pays & taps "I Paid" (or sends receipt photo)
 *   3. Admin receives 1-click [Approve & Send Activation Link] button in Telegram
 *   4. Bot generates time-limited `akp_live_...` key + Activation Link (expires after 30 days)
 *   5. User pastes Activation Link or Key into AngkorPix -> instant activation!
 */

const PLANS = {
  free: { label: "Free", credits: 10, priceUsd: 0, daysValid: 30 },
  standard: { label: "Standard", credits: 200, priceUsd: 3, daysValid: 30 },
  pro: { label: "Pro", credits: 500, priceUsd: 10, daysValid: 30 },
};

function jsonResponse(data, status = 200, extraHeaders = {}) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
      ...extraHeaders,
    },
  });
}

function htmlResponse(html, status = 200) {
  return new Response(html, {
    status,
    headers: { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store" },
  });
}

function getBearerToken(request) {
  const auth = request.headers.get("Authorization") || "";
  if (auth.startsWith("Bearer ")) {
    return auth.slice(7).trim();
  }
  return (request.headers.get("X-AngkorPix-Key") || "").trim();
}

function generateApiKey() {
  const bytes = new Uint8Array(24);
  crypto.getRandomValues(bytes);
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  return `akp_live_${hex}`;
}

function generateOrderCode() {
  const bytes = new Uint8Array(4);
  crypto.getRandomValues(bytes);
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("").toUpperCase();
  return `ORD-${hex}`;
}

async function issueMonthlyKey(env, { email = "", plan = "standard", credits = 200, daysValid = 30, existingKey = null }) {
  const expiresAt = new Date(Date.now() + daysValid * 86400 * 1000).toISOString();
  const apiKey = existingKey ? String(existingKey).trim() : generateApiKey();
  await env.DB.prepare(
    `INSERT INTO api_keys (api_key, email, plan, credits_remaining, credits_monthly, expires_at, active)
     VALUES (?, ?, ?, ?, ?, ?, 1)
     ON CONFLICT(api_key) DO UPDATE SET
       email = excluded.email,
       plan = excluded.plan,
       credits_remaining = api_keys.credits_remaining + excluded.credits_remaining,
       credits_monthly = excluded.credits_monthly,
       expires_at = excluded.expires_at,
       active = 1`
  )
    .bind(apiKey, email, plan, credits, credits, expiresAt)
    .run();
  return { apiKey, email, plan, credits, expiresAt };
}

async function authenticateKey(request, env) {
  const token = getBearerToken(request);
  if (!token) {
    return { error: jsonResponse({ error: "Missing API key (Authorization: Bearer akp_live_...)" }, 401) };
  }
  const row = await env.DB.prepare(
    "SELECT id, api_key, email, plan, credits_remaining, credits_monthly, expires_at, active FROM api_keys WHERE api_key = ?"
  )
    .bind(token)
    .first();

  if (!row || !row.active) {
    return { error: jsonResponse({ error: "Invalid or disabled API key" }, 401) };
  }

  const nowIso = new Date().toISOString();
  if (row.expires_at && row.expires_at < nowIso) {
    return {
      error: jsonResponse(
        {
          error: "Monthly subscription expired. Please renew your plan to continue.",
          expired: true,
          expiresAt: row.expires_at,
          plan: row.plan,
        },
        402
      ),
    };
  }
  return { account: row };
}

async function deductCredits(env, accountId, cost, action) {
  const res = await env.DB.prepare(
    "UPDATE api_keys SET credits_remaining = credits_remaining - ? WHERE id = ? AND credits_remaining >= ? RETURNING credits_remaining"
  )
    .bind(cost, accountId, cost)
    .first();

  if (!res) return null;
  await env.DB.prepare("INSERT INTO usage_logs (api_key_id, action, credits_cost, status) VALUES (?, ?, ?, 'ok')")
    .bind(accountId, action, cost)
    .run();
  return res.credits_remaining;
}

async function refundCredits(env, accountId, cost) {
  await env.DB.prepare("UPDATE api_keys SET credits_remaining = credits_remaining + ? WHERE id = ?")
    .bind(cost, accountId)
    .run();
}

function escapeHtml(s) {
  return String(s || "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

async function tgCall(env, method, payload) {
  const token = (env.TELEGRAM_BOT_TOKEN || "").trim();
  if (!token) return null;
  const resp = await fetch(`https://api.telegram.org/bot${token}/${method}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  return resp.json().catch(() => null);
}

async function sendPlanInvoice(env, chatId, username, planKey) {
  const plan = PLANS[planKey] || PLANS.standard;
  const orderCode = generateOrderCode();
  await env.DB.prepare(
    "INSERT INTO orders (order_code, telegram_chat_id, telegram_user, plan, amount_usd, credits, days_valid, status) VALUES (?, ?, ?, ?, ?, ?, ?, 'pending')"
  )
    .bind(orderCode, String(chatId), username || "", planKey, plan.priceUsd, plan.credits, plan.daysValid)
    .run();

  const caption =
    `💎 <b>AngkorPix ${escapeHtml(plan.label)} Plan</b>\n` +
    `• Credits: <b>${plan.credits} / ខែ (30 ថ្ងៃ)</b>\n` +
    `• តម្លៃ (Price): <b>$${plan.priceUsd}.00</b>\n` +
    `• លេខកូដបញ្ជាទិញ: <code>${escapeHtml(orderCode)}</code>\n\n` +
    `សូមស្កេន QR Code ខាងលើដើម្បីទូទាត់ប្រាក់ រួចផ្ញើរូបវិក្កយបត្រ (Screenshot) ឬចុចប៊ូតុងខាងក្រោម៖`;

  const replyMarkup = {
    inline_keyboard: [[{ text: "✅ ខ្ញុំបានបង់ប្រាក់ហើយ (I Paid)", callback_data: `paid:${orderCode}` }]],
  };

  const qrUrl = (env.PAYMENT_QR_URL || "").trim();
  if (qrUrl) {
    await tgCall(env, "sendPhoto", {
      chat_id: chatId,
      photo: qrUrl,
      caption,
      parse_mode: "HTML",
      reply_markup: replyMarkup,
    });
  } else {
    await tgCall(env, "sendMessage", {
      chat_id: chatId,
      text: caption,
      parse_mode: "HTML",
      reply_markup: replyMarkup,
    });
  }
}

async function handleTelegramWebhook(request, env, origin) {
  const update = await request.json().catch(() => null);
  if (!update) return jsonResponse({ ok: true });

  // 1. Inline button callbacks (plan selection, customer "I Paid", admin Approve/Reject)
  if (update.callback_query) {
    const cq = update.callback_query;
    const data = String(cq.data || "");
    const chatId = cq.message?.chat?.id;
    const username = cq.from?.username ? `@${cq.from.username}` : cq.from?.first_name || "Customer";
    await tgCall(env, "answerCallbackQuery", { callback_query_id: cq.id });

    if (data === "buy:standard" || data === "buy:pro") {
      await sendPlanInvoice(env, chatId, username, data.split(":")[1]);
      return jsonResponse({ ok: true });
    }

    if (data.startsWith("paid:")) {
      const orderCode = data.slice(5);
      const order = await env.DB.prepare("SELECT * FROM orders WHERE order_code = ?").bind(orderCode).first();
      if (!order) return jsonResponse({ ok: true });

      await tgCall(env, "sendMessage", {
        chat_id: chatId,
        text: `⏳ បានទទួលការជូនដំណឹងសម្រាប់ <b>${escapeHtml(orderCode)}</b> ហើយ! ក្រុមការងារកំពុងផ្ទៀងផ្ទាត់ ហើយនឹងផ្ញើ <b>Activation Link</b> ជូនបងក្នុងពេលឆាប់ៗនេះ។`,
        parse_mode: "HTML",
      });

      const adminChat = (env.ADMIN_TELEGRAM_CHAT_ID || "").trim();
      if (adminChat) {
        await tgCall(env, "sendMessage", {
          chat_id: adminChat,
          text:
            `🔔 <b>មានការបង់ប្រាក់ថ្មី (New Payment)</b>\n` +
            `• Order: <code>${escapeHtml(order.order_code)}</code>\n` +
            `• Customer: ${escapeHtml(order.telegram_user)} (<code>${escapeHtml(order.telegram_chat_id)}</code>)\n` +
            `• Plan: <b>${escapeHtml(order.plan.toUpperCase())}</b> (${order.credits} credits / ${order.days_valid}d)\n` +
            `• Amount: <b>$${order.amount_usd}</b>`,
          parse_mode: "HTML",
          reply_markup: {
            inline_keyboard: [
              [
                { text: "✅ Approve & Send Activation Link", callback_data: `approve:${order.order_code}` },
                { text: "❌ Reject", callback_data: `reject:${order.order_code}` },
              ],
            ],
          },
        });
      }
      return jsonResponse({ ok: true });
    }

    if (data.startsWith("approve:")) {
      const adminChat = (env.ADMIN_TELEGRAM_CHAT_ID || "").trim();
      if (adminChat && String(chatId) !== adminChat) {
        return jsonResponse({ ok: true });
      }
      const orderCode = data.slice(8);
      const order = await env.DB.prepare("SELECT * FROM orders WHERE order_code = ?").bind(orderCode).first();
      if (!order || order.status === "approved") {
        await tgCall(env, "sendMessage", { chat_id: chatId, text: `ℹ️ Order ${orderCode} already processed.` });
        return jsonResponse({ ok: true });
      }

      const issued = await issueMonthlyKey(env, {
        email: order.telegram_user,
        plan: order.plan,
        credits: order.credits,
        daysValid: order.days_valid,
      });
      await env.DB.prepare("UPDATE orders SET status = 'approved', issued_api_key = ? WHERE order_code = ?")
        .bind(issued.apiKey, orderCode)
        .run();

      const activateUrl = `${origin}/activate?key=${issued.apiKey}`;
      const expDate = issued.expiresAt.slice(0, 10);

      await tgCall(env, "sendMessage", {
        chat_id: order.telegram_chat_id,
        text:
          `🎉 <b>ការទូទាត់ជោគជ័យ! គម្រោង AngkorPix ${escapeHtml(order.plan.toUpperCase())} របស់អ្នករួចរាល់ហើយ</b>\n\n` +
          `• Credits: <b>${order.credits} / ខែ</b>\n` +
          `• ផុតកំណត់ (Expires): <b>${escapeHtml(expDate)}</b>\n\n` +
          `🔗 <b>Activation Link</b> (ចម្លងដាក់ក្នុង AngkorPix ▸ ជំនួយ ▸ គណនី AI &amp; API Key):\n` +
          `${escapeHtml(activateUrl)}\n\n` +
          `🔑 ឬចម្លង Key ផ្ទាល់:\n<code>${escapeHtml(issued.apiKey)}</code>`,
        parse_mode: "HTML",
      });

      await tgCall(env, "sendMessage", {
        chat_id: chatId,
        text: `✅ Approved ${orderCode}! Activation link sent to ${order.telegram_user} (expires ${expDate}).`,
      });
      return jsonResponse({ ok: true });
    }

    if (data.startsWith("reject:")) {
      const adminChat = (env.ADMIN_TELEGRAM_CHAT_ID || "").trim();
      if (adminChat && String(chatId) !== adminChat) return jsonResponse({ ok: true });
      const orderCode = data.slice(7);
      const order = await env.DB.prepare("SELECT * FROM orders WHERE order_code = ?").bind(orderCode).first();
      if (order) {
        await env.DB.prepare("UPDATE orders SET status = 'rejected' WHERE order_code = ?").bind(orderCode).run();
        await tgCall(env, "sendMessage", {
          chat_id: order.telegram_chat_id,
          text: `❌ Order <b>${escapeHtml(orderCode)}</b> មិនទាន់ផ្ទៀងផ្ទាត់ការបង់ប្រាក់ឃើញទេ។ សូមផ្ញើរូបវិក្កយបត្រច្បាស់លាស់ ឬទំនាក់ទំនង Admin។`,
          parse_mode: "HTML",
        });
      }
      return jsonResponse({ ok: true });
    }
  }

  // 2. Text / photo messages (/start plan_standard, /start plan_pro, receipt photo)
  if (update.message) {
    const msg = update.message;
    const chatId = msg.chat?.id;
    const text = String(msg.text || "").trim();
    const username = msg.from?.username ? `@${msg.from.username}` : msg.from?.first_name || "Customer";

    if (text.startsWith("/start")) {
      const arg = text.split(/\s+/)[1] || "";
      if (arg === "plan_standard") {
        await sendPlanInvoice(env, chatId, username, "standard");
        return jsonResponse({ ok: true });
      }
      if (arg === "plan_pro") {
        await sendPlanInvoice(env, chatId, username, "pro");
        return jsonResponse({ ok: true });
      }
      await tgCall(env, "sendMessage", {
        chat_id: chatId,
        text:
          `👋 សូមស្វាគមន៍មកកាន់ <b>AngkorPix Cloud AI</b>!\n\n` +
          `ជ្រើសរើសគម្រោង Credit ប្រចាំខែដែលអ្នកចង់ជាវ៖\n` +
          `• 🆓 <b>Free</b>: 10 Credits / ខែ (ដំណើរការផ្ទាល់ក្នុង AngkorPix)\n` +
          `• ⭐ <b>Standard</b>: 200 Credits / ខែ — <b>$3</b>\n` +
          `• 🚀 <b>Pro</b>: 500 Credits / ខែ — <b>$10</b>`,
        parse_mode: "HTML",
        reply_markup: {
          inline_keyboard: [
            [{ text: "⭐ Standard — 200 Credits ($3/ខែ)", callback_data: "buy:standard" }],
            [{ text: "🚀 Pro — 500 Credits ($10/ខែ)", callback_data: "buy:pro" }],
          ],
        },
      });
      return jsonResponse({ ok: true });
    }

    // Forward customer payment receipt photo to admin with latest pending order
    if (msg.photo && msg.photo.length > 0) {
      const latest = await env.DB.prepare(
        "SELECT * FROM orders WHERE telegram_chat_id = ? AND status = 'pending' ORDER BY created_at DESC LIMIT 1"
      )
        .bind(String(chatId))
        .first();
      const adminChat = (env.ADMIN_TELEGRAM_CHAT_ID || "").trim();
      if (latest && adminChat) {
        const photoId = msg.photo[msg.photo.length - 1].file_id;
        await tgCall(env, "sendPhoto", {
          chat_id: adminChat,
          photo: photoId,
          caption:
            `🧾 <b>Receipt for ${escapeHtml(latest.order_code)}</b>\n` +
            `Customer: ${escapeHtml(latest.telegram_user)}\n` +
            `Plan: <b>${escapeHtml(latest.plan.toUpperCase())}</b> ($${latest.amount_usd} · ${latest.credits} credits)`,
          parse_mode: "HTML",
          reply_markup: {
            inline_keyboard: [
              [
                { text: "✅ Approve & Send Activation Link", callback_data: `approve:${latest.order_code}` },
                { text: "❌ Reject", callback_data: `reject:${latest.order_code}` },
              ],
            ],
          },
        });
        await tgCall(env, "sendMessage", {
          chat_id: chatId,
          text: `✅ បានទទួលរូបវិក្កយបត្រសម្រាប់ <b>${escapeHtml(latest.order_code)}</b> ហើយ! Admin នឹងផ្ញើ Activation Link ជូនក្នុងពេលឆាប់ៗនេះ។`,
          parse_mode: "HTML",
        });
      }
    }
  }

  return jsonResponse({ ok: true });
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const path = url.pathname;

    // 1. Health & Plans metadata
    if (request.method === "GET" && path === "/v1/health") {
      return jsonResponse({
        ok: true,
        service: env.APP_NAME || "AngkorPix Cloud AI",
        plans: PLANS,
      });
    }

    // 2. Human-friendly Activation Link page (/activate?key=akp_live_...)
    if (request.method === "GET" && path === "/activate") {
      const key = (url.searchParams.get("key") || "").trim();
      const safeKey = key.replace(/[^a-zA-Z0-9_-]/g, "");
      return htmlResponse(`<!doctype html>
<html lang="km"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Activate AngkorPix Cloud AI</title>
<style>body{font-family:system-ui,sans-serif;background:#121318;color:#f2f3f5;display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0;padding:16px}
.card{background:#1d1f27;border:1px solid #2e3240;border-radius:12px;max-width:520px;width:100%;padding:24px;box-shadow:0 12px 32px rgba(0,0,0,.4)}
code{display:block;background:#0e1015;padding:12px;border-radius:8px;word-break:break-all;font-size:13px;color:#7fb0ff;margin:12px 0}
button{background:#2f7bf5;color:#fff;border:0;border-radius:8px;padding:10px 16px;font-weight:600;cursor:pointer;font-size:14px}</style>
</head><body><div class="card">
<h2>🔑 Activate AngkorPix Cloud AI</h2>
<p>ចម្លង Link ឬ Key ខាងក្រោម ទៅបិទភ្ជាប់ក្នុង <b>AngkorPix ▸ ជំនួយ (Help) ▸ គណនី AI និង API Key…</b> ហើយចុច <b>Activate</b>៖</p>
<code id="k">${safeKey || "(missing key)"}</code>
<button onclick="navigator.clipboard.writeText(document.getElementById('k').innerText);this.innerText='✅ Copied!'">📋 Copy API Key</button>
</div></body></html>`);
    }

    // 3. Free Plan monthly claim (10 credits / 30 days, 1 per device per month)
    if (request.method === "POST" && path === "/v1/free-trial") {
      const body = await request.json().catch(() => ({}));
      const deviceId = String(body.deviceId || "").trim().slice(0, 80);
      if (deviceId.length < 6) {
        return jsonResponse({ error: "Valid deviceId is required" }, 400);
      }
      const monthKey = new Date().toISOString().slice(0, 7); // YYYY-MM
      const existing = await env.DB.prepare("SELECT api_key FROM free_claims WHERE device_id = ? AND month_key = ?")
        .bind(deviceId, monthKey)
        .first();
      if (existing) {
        const row = await env.DB.prepare("SELECT plan, credits_remaining, expires_at FROM api_keys WHERE api_key = ?")
          .bind(existing.api_key)
          .first();
        return jsonResponse({
          ok: true,
          alreadyClaimed: true,
          apiKey: existing.api_key,
          plan: row?.plan || "free",
          creditsRemaining: row?.credits_remaining ?? 0,
          expiresAt: row?.expires_at || "",
        });
      }
      const issued = await issueMonthlyKey(env, {
        email: `free-${deviceId.slice(0, 8)}`,
        plan: "free",
        credits: PLANS.free.credits,
        daysValid: PLANS.free.daysValid,
      });
      await env.DB.prepare("INSERT INTO free_claims (device_id, month_key, api_key) VALUES (?, ?, ?)")
        .bind(deviceId, monthKey, issued.apiKey)
        .run();
      return jsonResponse({
        ok: true,
        apiKey: issued.apiKey,
        plan: "free",
        creditsRemaining: issued.credits,
        expiresAt: issued.expiresAt,
      });
    }

    // 4. Customer account & credit balance check
    if (request.method === "GET" && path === "/v1/account") {
      const auth = await authenticateKey(request, env);
      if (auth.error) return auth.error;
      const a = auth.account;
      return jsonResponse({
        ok: true,
        email: a.email,
        plan: a.plan,
        creditsRemaining: a.credits_remaining,
        creditsMonthly: a.credits_monthly,
        expiresAt: a.expires_at,
        active: Boolean(a.active),
      });
    }

    // 5. Cloud AI Generative Fill / Inpaint (Cloudflare Workers AI)
    if (request.method === "POST" && path === "/v1/ai/generative-fill") {
      const auth = await authenticateKey(request, env);
      if (auth.error) return auth.error;
      const cost = Number(env.COST_GENERATIVE_FILL || 2);

      let body;
      try {
        body = await request.json();
      } catch {
        return jsonResponse({ error: "Invalid JSON body" }, 400);
      }

      const prompt = String(body.prompt || "photorealistic seamless fill").slice(0, 500);
      const image = body.image;
      const mask = body.mask;
      if (!Array.isArray(image) || !Array.isArray(mask)) {
        return jsonResponse({ error: "`image` and `mask` byte arrays are required" }, 400);
      }

      const remaining = await deductCredits(env, auth.account.id, cost, "generative_fill");
      if (remaining === null) {
        return jsonResponse({ error: "Insufficient credits. Please upgrade or renew your monthly plan." }, 402);
      }

      try {
        const result = await env.AI.run("@cf/runwayml/stable-diffusion-v1-5-inpainting", {
          prompt,
          image,
          mask,
          num_steps: 20,
        });
        return new Response(result, {
          status: 200,
          headers: { "Content-Type": "image/png", "X-Credits-Remaining": String(remaining) },
        });
      } catch (err) {
        await refundCredits(env, auth.account.id, cost);
        return jsonResponse({ error: `Upstream AI error: ${err.message || err}` }, 502);
      }
    }

    // 6. Cloud AI Remove Background HD
    if (request.method === "POST" && path === "/v1/ai/remove-bg") {
      const auth = await authenticateKey(request, env);
      if (auth.error) return auth.error;
      if (!env.REMOVEBG_API_KEY) {
        return jsonResponse({ error: "Cloud Remove-BG provider is not configured on server" }, 503);
      }
      const cost = Number(env.COST_REMOVE_BG || 1);
      const remaining = await deductCredits(env, auth.account.id, cost, "remove_bg");
      if (remaining === null) {
        return jsonResponse({ error: "Insufficient credits. Please upgrade or renew your monthly plan." }, 402);
      }

      try {
        const formData = await request.formData();
        const upstream = await fetch("https://api.remove.bg/v1.0/removebg", {
          method: "POST",
          headers: { "X-Api-Key": env.REMOVEBG_API_KEY },
          body: formData,
        });
        if (!upstream.ok) {
          await refundCredits(env, auth.account.id, cost);
          return jsonResponse({ error: `Upstream remove-bg failed (${upstream.status})` }, 502);
        }
        const buf = await upstream.arrayBuffer();
        return new Response(buf, {
          status: 200,
          headers: { "Content-Type": "image/png", "X-Credits-Remaining": String(remaining) },
        });
      } catch (err) {
        await refundCredits(env, auth.account.id, cost);
        return jsonResponse({ error: `Upstream remove-bg error: ${err.message || err}` }, 502);
      }
    }

    // 7. Telegram Bot Webhook (QR Code Payment + Admin 1-Click Approve -> Activation Link)
    if (request.method === "POST" && path === "/v1/telegram/webhook") {
      return handleTelegramWebhook(request, env, url.origin);
    }

    // 8. Admin endpoint: Issue or renew a monthly customer API key directly
    if (request.method === "POST" && path === "/v1/admin/keys") {
      const secret = (request.headers.get("X-Admin-Secret") || "").trim();
      const expected = (env.ADMIN_SECRET || "").trim();
      if (!expected || secret !== expected) {
        return jsonResponse({ error: "Unauthorized" }, 403);
      }
      const body = await request.json().catch(() => ({}));
      const planKey = String(body.plan || "standard").toLowerCase();
      const preset = PLANS[planKey] || PLANS.standard;
      const issued = await issueMonthlyKey(env, {
        email: String(body.email || "").trim(),
        plan: planKey,
        credits: Math.max(1, Number(body.credits || preset.credits)),
        daysValid: Math.max(1, Number(body.daysValid || preset.daysValid)),
        existingKey: body.apiKey || null,
      });
      return jsonResponse(
        {
          ok: true,
          ...issued,
          activationLink: `${url.origin}/activate?key=${issued.apiKey}`,
        },
        201
      );
    }

    return jsonResponse({ error: "Not found" }, 404);
  },
};
