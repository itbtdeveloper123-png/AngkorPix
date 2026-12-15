//! `help.aiAccount`: Manage AngkorPix Cloud AI subscription plans (Free 10/mo, Standard 200/mo $3,
//! Pro 500/mo $10), Activation Link / API Key verification, and live monthly credit balance.

use serde_json::{Value, json};

use crate::commands::{CommandSpec, bad};
use crate::{Result, Session};

pub const DEFAULT_API_URL: &str = "https://angkorpix-api-proxy.angkorpix-cloud.workers.dev";

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: "help.aiAccount",
        label: "AI Account & API Key…",
        menu: &["Help"],
        shortcut: None,
        params: r#"{"action":"get"|"save"|"verify"|"claimFree"|"logout"="get","apiUrl":"string?","apiKey":"string?","telegramBot":"string?"} → manages Cloud AI Activation Link / API key and monthly credits"#,
        enabled: |_| Ok(()),
        run: run_ai_account,
        journal: false,
    }]
}

/// Extracts an API key from either a raw key (`akp_live_...`) or a full Activation Link
/// (`https://.../activate?key=akp_live_...` or `angkorpix://activate?key=akp_live_...`).
pub fn extract_api_key(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(idx) = trimmed.find("key=") {
        let rest = &trimmed[idx + 4..];
        let end = rest.find(['&', '#', ' ', '\r', '\n']).unwrap_or(rest.len());
        return rest[..end].trim().to_string();
    }
    trimmed.to_string()
}

fn ensure_device_id(s: &mut Session) -> String {
    let cur = s.prefs().ai_cloud.device_id.trim().to_string();
    if cur.len() >= 8 {
        return cur;
    }
    // Stable pseudo-unique device identifier (no personal info) for Free 10-credit monthly quota.
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let id = format!("akp_dev_{:016x}", (now as u64) ^ 0x9e37_79b9_7f4a_7c15);
    s.prefs.edit(|p| p.ai_cloud.device_id = id.clone());
    id
}

fn run_ai_account(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "help.aiAccount";
    if !p.is_object() && !p.is_null() {
        return Err(bad(CMD, "params must be an object"));
    }

    let action = p.get("action").and_then(Value::as_str).unwrap_or("get");
    match action {
        "get" => Ok(account_snapshot(s)),
        "save" => {
            apply_url_and_key(s, p, CMD)?;
            Ok(account_snapshot(s))
        }
        "logout" => {
            s.prefs.edit(|prefs| {
                prefs.ai_cloud.api_key.clear();
                prefs.ai_cloud.cached_email.clear();
                prefs.ai_cloud.cached_plan = "Free Offline".into();
                prefs.ai_cloud.cached_credits = 0;
                prefs.ai_cloud.cached_expires_at.clear();
            });
            Ok(account_snapshot(s))
        }
        "claimFree" => {
            apply_url_and_key(s, p, CMD)?;
            let url = resolve_api_url(s);
            let dev_id = ensure_device_id(s);
            let info = request_free_trial(&url, &dev_id).map_err(|e| bad(CMD, e))?;
            s.prefs.edit(|prefs| {
                prefs.ai_cloud.api_key = info.api_key;
                prefs.ai_cloud.cached_plan = info.plan;
                prefs.ai_cloud.cached_credits = info.credits;
                prefs.ai_cloud.cached_expires_at = info.expires_at;
            });
            Ok(account_snapshot(s))
        }
        "verify" => {
            apply_url_and_key(s, p, CMD)?;
            let url = resolve_api_url(s);
            let key = extract_api_key(&s.prefs().ai_cloud.api_key);
            if key.is_empty() {
                return Err(bad(CMD, "Please paste your Activation Link or API key."));
            }
            if !url.starts_with("https://") && !url.starts_with("http://localhost") && !url.starts_with("http://127.0.0.1") {
                return Err(bad(CMD, "API URL must start with https:// (or http://localhost for local testing)"));
            }
            let info = fetch_account_status(&url, &key).map_err(|e| bad(CMD, e))?;
            s.prefs.edit(|prefs| {
                prefs.ai_cloud.api_key = key;
                prefs.ai_cloud.cached_email = info.email;
                prefs.ai_cloud.cached_plan = info.plan;
                prefs.ai_cloud.cached_credits = info.credits;
                prefs.ai_cloud.cached_expires_at = info.expires_at;
            });
            Ok(account_snapshot(s))
        }
        other => Err(bad(CMD, format!("unknown action `{other}` (use get, save, verify, claimFree, or logout)"))),
    }
}

fn resolve_api_url(s: &Session) -> String {
    let raw = s.prefs().ai_cloud.api_url.trim().trim_end_matches('/');
    if raw.is_empty() || raw == "https://api.angkorpix.com" {
        DEFAULT_API_URL.to_string()
    } else {
        raw.to_string()
    }
}

fn apply_url_and_key(s: &mut Session, p: &Value, cmd: &str) -> Result<()> {
    let next_url = if let Some(v) = p.get("apiUrl") {
        let u = v.as_str().ok_or_else(|| bad(cmd, "`apiUrl` must be a string"))?.trim();
        (!u.is_empty()).then(|| u.trim_end_matches('/').to_string())
    } else {
        None
    };
    let next_key = if let Some(v) = p.get("apiKey") {
        Some(extract_api_key(v.as_str().ok_or_else(|| bad(cmd, "`apiKey` must be a string"))?))
    } else {
        None
    };
    let next_bot = if let Some(v) = p.get("telegramBot") {
        let b = v.as_str().ok_or_else(|| bad(cmd, "`telegramBot` must be a string"))?.trim().trim_start_matches('@');
        (!b.is_empty()).then(|| b.to_string())
    } else {
        None
    };
    if next_url.is_some() || next_key.is_some() || next_bot.is_some() {
        s.prefs.edit(|prefs| {
            if let Some(u) = next_url {
                prefs.ai_cloud.api_url = u;
            }
            if let Some(k) = next_key {
                prefs.ai_cloud.api_key = k;
            }
            if let Some(b) = next_bot {
                prefs.ai_cloud.telegram_bot = b;
            }
        });
    }
    Ok(())
}

fn account_snapshot(s: &Session) -> Value {
    let cfg = &s.prefs().ai_cloud;
    json!({
        "apiUrl": resolve_api_url(s),
        "apiKey": cfg.api_key,
        "telegramBot": cfg.telegram_bot,
        "connected": !cfg.api_key.trim().is_empty(),
        "email": cfg.cached_email,
        "plan": cfg.cached_plan,
        "credits": cfg.cached_credits,
        "expiresAt": cfg.cached_expires_at,
    })
}

struct VerifiedAccount {
    api_key: String,
    email: String,
    plan: String,
    credits: i64,
    expires_at: String,
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch_account_status(base_url: &str, api_key: &str) -> std::result::Result<VerifiedAccount, String> {
    let endpoint = format!("{base_url}/v1/account");
    let curl_cmd = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = std::process::Command::new(curl_cmd);
    cmd.arg("-sS")
        .arg("--max-time")
        .arg("12")
        .arg("-H")
        .arg(format!("Authorization: Bearer {api_key}"))
        .arg("-H")
        .arg("Accept: application/json")
        .arg(&endpoint);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd.output().map_err(|e| format!("failed to contact API server: {e}"))?;
    let body = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() && body.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("connection failed: {}", err.trim()));
    }
    let parsed: Value = serde_json::from_str(body.trim()).map_err(|e| format!("invalid server response: {e}"))?;
    if let Some(err) = parsed.get("error").and_then(Value::as_str) {
        return Err(err.to_string());
    }
    Ok(VerifiedAccount {
        api_key: api_key.to_string(),
        email: parsed.get("email").and_then(Value::as_str).unwrap_or("").to_string(),
        plan: parsed.get("plan").and_then(Value::as_str).unwrap_or("Pro").to_string(),
        credits: parsed.get("creditsRemaining").and_then(Value::as_i64).unwrap_or(0),
        expires_at: parsed.get("expiresAt").and_then(Value::as_str).unwrap_or("").to_string(),
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn request_free_trial(base_url: &str, device_id: &str) -> std::result::Result<VerifiedAccount, String> {
    let endpoint = format!("{base_url}/v1/free-trial");
    let payload = json!({ "deviceId": device_id }).to_string();
    let curl_cmd = if cfg!(windows) { "curl.exe" } else { "curl" };
    let mut cmd = std::process::Command::new(curl_cmd);
    cmd.arg("-sS")
        .arg("--max-time")
        .arg("12")
        .arg("-X")
        .arg("POST")
        .arg("-H")
        .arg("Content-Type: application/json")
        .arg("-d")
        .arg(&payload)
        .arg(&endpoint);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd.output().map_err(|e| format!("failed to contact API server: {e}"))?;
    let body = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() && body.trim().is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("connection failed: {}", err.trim()));
    }
    let parsed: Value = serde_json::from_str(body.trim()).map_err(|e| format!("invalid server response: {e}"))?;
    if let Some(err) = parsed.get("error").and_then(Value::as_str) {
        return Err(err.to_string());
    }
    Ok(VerifiedAccount {
        api_key: parsed.get("apiKey").and_then(Value::as_str).unwrap_or("").to_string(),
        email: String::new(),
        plan: parsed.get("plan").and_then(Value::as_str).unwrap_or("free").to_string(),
        credits: parsed.get("creditsRemaining").and_then(Value::as_i64).unwrap_or(10),
        expires_at: parsed.get("expiresAt").and_then(Value::as_str).unwrap_or("").to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
fn fetch_account_status(_base_url: &str, _api_key: &str) -> std::result::Result<VerifiedAccount, String> {
    Err("Cloud AI verification is available on the desktop app".into())
}

#[cfg(target_arch = "wasm32")]
fn request_free_trial(_base_url: &str, _device_id: &str) -> std::result::Result<VerifiedAccount, String> {
    Err("Free trial claim is available on the desktop app".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_key_from_activation_links_and_raw_keys() {
        assert_eq!(extract_api_key("akp_live_abc123"), "akp_live_abc123");
        assert_eq!(
            extract_api_key("https://angkorpix-api-proxy.angkorpix-cloud.workers.dev/activate?key=akp_live_xyz789"),
            "akp_live_xyz789"
        );
        assert_eq!(extract_api_key("angkorpix://activate?key=akp_live_999&plan=pro"), "akp_live_999");
    }

    #[test]
    fn save_get_and_logout_round_trip() {
        let mut s = Session::new();
        let saved = s
            .execute(
                "help.aiAccount",
                json!({"action": "save", "apiKey": "https://angkorpix-api-proxy.angkorpix-cloud.workers.dev/activate?key=akp_live_test123"}),
            )
            .unwrap();
        assert_eq!(saved["apiUrl"], DEFAULT_API_URL);
        assert_eq!(saved["apiKey"], "akp_live_test123");
        assert_eq!(saved["connected"], true);

        let out = s.execute("help.aiAccount", json!({"action": "logout"})).unwrap();
        assert_eq!(out["connected"], false);
        assert_eq!(out["apiKey"], "");
        assert_eq!(out["plan"], "Free Offline");
    }

    #[test]
    fn rejects_bad_params() {
        let mut s = Session::new();
        assert!(s.execute("help.aiAccount", json!({"action": "bogus"})).is_err());
        assert!(s.execute("help.aiAccount", json!({"action": "verify", "apiKey": ""})).is_err());
        assert!(s.execute("help.aiAccount", json!({"action": "verify", "apiUrl": "http://insecure.example", "apiKey": "k"})).is_err());
    }
}
