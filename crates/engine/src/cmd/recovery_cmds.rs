//! Session Crash Recovery Commands:
//! - `session.checkRecovery`: Inspects the recovery folder and reports recoverable sessions.
//! - `session.saveRecoverySnapshot`: Triggers an immediate recovery snapshot save of the active document.
//! - `session.restoreRecovery`: Restores a document from a recovery snapshot bundle.
//! - `session.clearRecovery`: Discards recovery bundles.

use std::path::PathBuf;

use photocraft_format::{Autosaver, SaveOptions, discard_recovery, list_recovery, recover};
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{EngineError, Result, Session};

/// Returns the platform default recovery directory
pub fn default_recovery_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("PHOTOCRAFT_RECOVERY_DIR") {
        return PathBuf::from(dir);
    }
    if let Ok(config_dir) = std::env::var("PHOTOCRAFT_CONFIG_DIR") {
        return PathBuf::from(config_dir).join("Recovery");
    }
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("Photocraft").join("Recovery");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join("Library/Application Support/Photocraft/Recovery");
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        if let Ok(state) = std::env::var("XDG_STATE_HOME") {
            return PathBuf::from(state).join("photocraft/Recovery");
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".local/state/photocraft/Recovery");
        }
    }
    std::env::temp_dir().join("photocraft-recovery")
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "session.checkRecovery",
            label: "Check Crash Recovery Sessions",
            menu: &[],
            shortcut: None,
            params: r#"{"dir":str?} -> {hasRecovery:bool,count:num,entries:[...]}"#,
            enabled: crate::cmd::always,
            run: run_check_recovery,
            journal: false,
        },
        CommandSpec {
            id: "session.saveRecoverySnapshot",
            label: "Save Crash Recovery Snapshot",
            menu: &["File", "Recovery"],
            shortcut: None,
            params: r#"{"dir":str?} -> {saved:bool,key:str,name:str}"#,
            enabled: crate::cmd::has_doc,
            run: run_save_recovery_snapshot,
            journal: true,
        },
        CommandSpec {
            id: "session.restoreRecovery",
            label: "Restore Crash Recovery Snapshot",
            menu: &["File", "Recovery"],
            shortcut: None,
            params: r#"{"key":str?,"dir":str?} -> {restored:bool,name:str,layers:num}"#,
            enabled: crate::cmd::always,
            run: run_restore_recovery,
            journal: true,
        },
        CommandSpec {
            id: "session.clearRecovery",
            label: "Clear Crash Recovery Snapshots",
            menu: &["File", "Recovery"],
            shortcut: None,
            params: r#"{"key":str?,"dir":str?} -> {cleared:bool,count:num}"#,
            enabled: crate::cmd::always,
            run: run_clear_recovery,
            journal: false,
        },
    ]
}

/// Lists recoverable sessions from recovery folder
fn run_check_recovery(_s: &mut Session, p: &Value) -> Result<Value> {
    let dir = p.get("dir").and_then(Value::as_str).map(PathBuf::from).unwrap_or_else(default_recovery_dir);

    let entries = list_recovery(&dir);
    let count = entries.len();

    let list: Vec<Value> = entries
        .into_iter()
        .map(|e| {
            json!({
                "key": e.info.key,
                "name": e.info.document_name,
                "savedAt": e.info.saved_at,
                "revision": e.info.revision,
                "originalPath": e.info.original_path,
                "bundle": e.bundle.to_string_lossy()
            })
        })
        .collect();

    Ok(json!({
        "hasRecovery": count > 0,
        "count": count,
        "recoveryDir": dir.to_string_lossy(),
        "entries": list
    }))
}

/// Triggers an immediate recovery snapshot of the active document
fn run_save_recovery_snapshot(s: &mut Session, p: &Value) -> Result<Value> {
    let dir = p.get("dir").and_then(Value::as_str).map(PathBuf::from).unwrap_or_else(default_recovery_dir);

    let (doc_snapshot, doc_name, key, revision, original_path) = {
        let d = s.active().ok_or(EngineError::NoDocument)?;
        let name = d.doc.name.clone();
        let key = format!("doc_{}_{}", d.doc.id.0, sanitize_filename(&name));
        (d.doc.clone(), name, key, d.revision, d.path.clone())
    };

    let autosaver = Autosaver::new(&dir, &key);
    let _ = autosaver.request_checked(doc_snapshot, revision, original_path, SaveOptions::default());
    let _ = autosaver.flush();

    Ok(json!({
        "saved": true,
        "name": doc_name,
        "key": key,
        "recoveryDir": dir.to_string_lossy()
    }))
}

/// Restores a document from recovery
fn run_restore_recovery(s: &mut Session, p: &Value) -> Result<Value> {
    let dir = p.get("dir").and_then(Value::as_str).map(PathBuf::from).unwrap_or_else(default_recovery_dir);
    let target_key = p.get("key").and_then(Value::as_str);

    let entries = list_recovery(&dir);
    if entries.is_empty() {
        return Err(EngineError::Other("No recovery snapshots found".into()));
    }

    let entry = if let Some(key) = target_key {
        entries.into_iter().find(|e| e.info.key == key).ok_or_else(|| EngineError::Other(format!("Recovery snapshot with key '{key}' not found")))?
    } else {
        // Recover latest snapshot
        entries.into_iter().max_by_key(|e| e.info.saved_at).ok_or_else(|| EngineError::Other("No recovery snapshot available".into()))?
    };

    let doc = recover(&entry).map_err(|e| EngineError::Other(format!("Failed to recover document bundle: {e}")))?;
    let doc_name = doc.name.clone();
    let layer_count = doc.layers.len();

    let doc_idx = s.add_document(doc, None);

    Ok(json!({
        "restored": true,
        "documentIndex": doc_idx,
        "name": doc_name,
        "layers": layer_count
    }))
}

/// Clears recovery entries
fn run_clear_recovery(_s: &mut Session, p: &Value) -> Result<Value> {
    let dir = p.get("dir").and_then(Value::as_str).map(PathBuf::from).unwrap_or_else(default_recovery_dir);
    let target_key = p.get("key").and_then(Value::as_str);

    let entries = list_recovery(&dir);
    let mut cleared_count = 0;

    for entry in entries {
        if target_key.is_some_and(|key| entry.info.key != key) {
            continue;
        }
        if discard_recovery(&dir, &entry).is_ok() {
            cleared_count += 1;
        }
    }

    Ok(json!({
        "cleared": true,
        "count": cleared_count
    }))
}

fn sanitize_filename(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_recovery_specs() {
        let specs = specs();
        assert_eq!(specs.len(), 4);
        assert!(specs.iter().any(|s| s.id == "session.checkRecovery"));
        assert!(specs.iter().any(|s| s.id == "session.saveRecoverySnapshot"));
        assert!(specs.iter().any(|s| s.id == "session.restoreRecovery"));
        assert!(specs.iter().any(|s| s.id == "session.clearRecovery"));
    }
}
