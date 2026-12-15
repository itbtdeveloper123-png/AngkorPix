/**
 * AngkorPix Cloud AI Backend Proxy (Cloudflare Workers + D1 + Workers AI)
 *
 * Keeps all upstream AI provider secrets (Cloudflare AI, Remove.bg, Gemini, Fal.ai)
 * strictly on the server while billing customers monthly via personal API keys (`akp_live_...`).
 */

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

function getBearerToken(request) {
  const auth = request.headers.get("Authorization") || "";
  if (auth.startsWith("Bearer ")) {
    return auth.slice(7).trim();
  }
  const alt = request.headers.get("X-AngkorPix-Key") || "";
  return alt.trim();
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
          error: "Monthly subscription expired. Please renew your plan.",
          expired: true,
          expiresAt: row.expires_at,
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

  if (!res) {
    return null;
  }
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

function generateApiKey() {
  const bytes = new Uint8Array(24);
  crypto.getRandomValues(bytes);
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  return `akp_live_${hex}`;
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const path = url.pathname;

    // 1. Health check
    if (request.method === "GET" && path === "/v1/health") {
      return jsonResponse({ ok: true, service: env.APP_NAME || "AngkorPix Cloud AI" });
    }

    // 2. Customer account & credit balance check (called by AngkorPix "Verify & Save" UI)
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

    // 3. Cloud AI Generative Fill / Inpaint (Cloudflare Workers AI)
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
      const image = body.image; // array of bytes [0..255]
      const mask = body.mask; // array of bytes [0..255]
      if (!Array.isArray(image) || !Array.isArray(mask)) {
        return jsonResponse({ error: "`image` and `mask` byte arrays are required" }, 400);
      }

      const remaining = await deductCredits(env, auth.account.id, cost, "generative_fill");
      if (remaining === null) {
        return jsonResponse({ error: "Insufficient credits. Please top up or renew your monthly plan." }, 402);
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
          headers: {
            "Content-Type": "image/png",
            "X-Credits-Remaining": String(remaining),
          },
        });
      } catch (err) {
        await refundCredits(env, auth.account.id, cost);
        return jsonResponse({ error: `Upstream AI error: ${err.message || err}` }, 502);
      }
    }

    // 4. Cloud AI Remove Background HD (proxied with server-side REMOVEBG_API_KEY)
    if (request.method === "POST" && path === "/v1/ai/remove-bg") {
      const auth = await authenticateKey(request, env);
      if (auth.error) return auth.error;
      if (!env.REMOVEBG_API_KEY) {
        return jsonResponse({ error: "Cloud Remove-BG provider is not configured on server" }, 503);
      }
      const cost = Number(env.COST_REMOVE_BG || 1);
      const remaining = await deductCredits(env, auth.account.id, cost, "remove_bg");
      if (remaining === null) {
        return jsonResponse({ error: "Insufficient credits. Please top up or renew your monthly plan." }, 402);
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
          headers: {
            "Content-Type": "image/png",
            "X-Credits-Remaining": String(remaining),
          },
        });
      } catch (err) {
        await refundCredits(env, auth.account.id, cost);
        return jsonResponse({ error: `Upstream remove-bg error: ${err.message || err}` }, 502);
      }
    }

    // 5. Admin endpoint: Issue or renew a monthly customer API key (hook to ABA PayWay / KHQR / Stripe webhook)
    if (request.method === "POST" && path === "/v1/admin/keys") {
      const secret = (request.headers.get("X-Admin-Secret") || "").trim();
      const expected = (env.ADMIN_SECRET || "").trim();
      if (!expected || secret !== expected) {
        return jsonResponse({ error: "Unauthorized" }, 403);
      }
      const body = await request.json().catch(() => ({}));
      const email = String(body.email || "").trim();
      const plan = String(body.plan || "pro").trim();
      const credits = Math.max(1, Number(body.credits || 200));
      const days = Math.max(1, Number(body.daysValid || 30));
      const expiresAt = new Date(Date.now() + days * 86400 * 1000).toISOString();
      const apiKey = body.apiKey ? String(body.apiKey).trim() : generateApiKey();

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

      return jsonResponse({ ok: true, apiKey, email, plan, credits, expiresAt }, 201);
    }

    return jsonResponse({ error: "Not found" }, 404);
  },
};
