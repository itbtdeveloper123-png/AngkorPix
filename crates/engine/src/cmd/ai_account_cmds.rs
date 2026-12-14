//! `help.aiAccount`: Manage AngkorPix Cloud AI subscription API key, endpoint URL,
//! and live monthly credit balance verification against the AngkorPix Backend API Proxy.

use serde_json::{Value, json};

use crate::commands::{CommandSpec, bad};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: "help.aiAccount",
        label: "AI Account & API Key…",
        menu: &["Help"],
        shortcut: None,
        params: r#"{"action":"get"|"save"|"verify"|"logout"="get","apiUrl":"string?","apiKey":"string?"} → manages Cloud AI API key and checks monthly credit balance"#,
        enabled: |_| Ok(()),
        run: run_ai_account,
        journal: false,
    }]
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
        "verify" => {
            apply_url_and_key(s, p, CMD)?;
            let (url, key) = {
                let cfg = &s.prefs().ai_cloud;
                (cfg.api_url.trim().trim_end_matches('/').to_string(), cfg.api_key.trim().to_string())
            };
            if key.is_empty() {
                return Err(bad(CMD, "API key is empty. Please enter your AngkorPix API key."));
            }
            if !url.starts_with("https://") && !url.starts_with("http://localhost") && !url.starts_with("http://127.0.0.1") {
                return Err(bad(CMD, "API URL must start with https:// (or http://localhost for local testing)"));
            }
            let info = fetch_account_status(&url, &key).map_err(|e| bad(CMD, e))?;
            s.prefs.edit(|prefs| {
                prefs.ai_cloud.cached_email = info.email;
                prefs.ai_cloud.cached_plan = info.plan;
                prefs.ai_cloud.cached_credits = info.credits;
                prefs.ai_cloud.cached_expires_at = info.expires_at;
            });
            Ok(account_snapshot(s))
        }
        other => Err(bad(CMD, format!("unknown action `{other}` (use get, save, verify, or logout)"))),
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
        Some(v.as_str().ok_or_else(|| bad(cmd, "`apiKey` must be a string"))?.trim().to_string())
    } else {
        None
    };
    if next_url.is_some() || next_key.is_some() {
        s.prefs.edit(|prefs| {
            if let Some(u) = next_url {
                prefs.ai_cloud.api_url = u;
            }
            if let Some(k) = next_key {
                prefs.ai_cloud.api_key = k;
            }
        });
    }
    Ok(())
}

fn account_snapshot(s: &Session) -> Value {
    let cfg = &s.prefs().ai_cloud;
    json!({
        "apiUrl": cfg.api_url,
        "apiKey": cfg.api_key,
        "connected": !cfg.api_key.trim().is_empty(),
        "email": cfg.cached_email,
        "plan": cfg.cached_plan,
        "credits": cfg.cached_credits,
        "expiresAt": cfg.cached_expires_at,
    })
}

struct VerifiedAccount {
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
        email: parsed.get("email").and_then(Value::as_str).unwrap_or("").to_string(),
        plan: parsed.get("plan").and_then(Value::as_str).unwrap_or("Pro").to_string(),
        credits: parsed.get("creditsRemaining").and_then(Value::as_i64).unwrap_or(0),
        expires_at: parsed.get("expiresAt").and_then(Value::as_str).unwrap_or("").to_string(),
    })
}

#[cfg(target_arch = "wasm32")]
fn fetch_account_status(_base_url: &str, _api_key: &str) -> std::result::Result<VerifiedAccount, String> {
    Err("Cloud AI verification is available on the desktop app".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_get_and_logout_round_trip() {
        let mut s = Session::new();
        let saved = s
            .execute("help.aiAccount", json!({"action": "save", "apiUrl": "https://api.angkorpix.com/", "apiKey": "akp_live_test123"}))
            .unwrap();
        assert_eq!(saved["apiUrl"], "https://api.angkorpix.com");
        assert_eq!(saved["connected"], true);

        let got = s.execute("help.aiAccount", json!({"action": "get"})).unwrap();
        assert_eq!(got["apiKey"], "akp_live_test123");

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
