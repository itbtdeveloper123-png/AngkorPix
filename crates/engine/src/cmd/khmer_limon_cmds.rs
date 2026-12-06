//! Limon <-> Khmer Unicode text converter commands:
//! `type.limonToUnicode`: converts legacy Limon ASCII encoded text into standard Khmer Unicode.
//! `type.unicodeToLimon`: converts standard Khmer Unicode into Limon ASCII format.
//!
//! Handles visual reordering of pre-vowels (e, E, O, etc.), sub-consonants (x + key),
//! diacritics, and punctuation.

use serde_json::{Value, json};
use photocraft_doc::LayerContent;

use crate::commands::{CommandSpec, layer_param};
use crate::{EngineError, Result, Session};

/// Converts a Limon S1/R1 ASCII string to standard Khmer Unicode.
pub fn limon_to_unicode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    // Helper to check if a char is a pre-vowel in Limon
    let is_pre_vowel = |c: char| matches!(c, 'e' | 'E' | 'O' | 'o');

    while i < len {
        let c = chars[i];

        // Check for Limon pre-vowels: in Limon, 'e', 'E', 'O', 'o' appear BEFORE the consonant!
        if is_pre_vowel(c) && i + 1 < len {
            let pre_v = c;
            i += 1;

            // Collect the base consonant
            let mut base_consonant = String::new();
            if i < len {
                let cons_char = chars[i];
                if let Some(kh_cons) = limon_char_to_consonant(cons_char) {
                    base_consonant.push_str(kh_cons);
                    i += 1;
                } else {
                    base_consonant.push(cons_char);
                    i += 1;
                }
            }

            // Check for sub-consonants following the base consonant (x + key)
            let mut sub_consonants = String::new();
            while i + 1 < len && (chars[i] == 'x' || chars[i] == 'X') {
                i += 1;
                let sub_char = chars[i];
                sub_consonants.push('\u{17D2}'); // Coeng
                if let Some(kh_sub) = limon_char_to_consonant(sub_char) {
                    sub_consonants.push_str(kh_sub);
                } else {
                    sub_consonants.push(sub_char);
                }
                i += 1;
            }

            // Append consonant + sub-consonants
            out.push_str(&base_consonant);
            out.push_str(&sub_consonants);

            // Now append the logical vowel corresponding to pre-vowel
            match pre_v {
                'e' => {
                    // Check if followed by 'A' (e...A -> ោ) or 'a' (e...a -> ៀ / ើ)
                    if i < len && chars[i] == 'A' {
                        out.push('\u{17C4}'); // ោ
                        i += 1;
                    } else if i < len && chars[i] == 'a' {
                        out.push('\u{17C0}'); // ៀ
                        i += 1;
                    } else if i < len && (chars[i] == 'I' || chars[i] == 'i') {
                        out.push('\u{17BE}'); // ើ
                        i += 1;
                    } else if i < len && (chars[i] == 'W' || chars[i] == 'w') {
                        out.push('\u{17BF}'); // ឿ
                        i += 1;
                    } else {
                        out.push('\u{17C1}'); // េ
                    }
                }
                'E' => out.push('\u{17C2}'), // ែ
                'O' => out.push('\u{17C5}'), // ៅ
                'o' => out.push('\u{17C3}'), // ៃ
                _ => {}
            }
            continue;
        }

        // Subconsonant sign 'x' or 'X' in normal position
        if (c == 'x' || c == 'X') && i + 1 < len {
            i += 1;
            let sub_c = chars[i];
            out.push('\u{17D2}'); // Coeng
            if let Some(kh) = limon_char_to_consonant(sub_c) {
                out.push_str(kh);
            } else {
                out.push(sub_c);
            }
            i += 1;
            continue;
        }

        // Direct character mapping
        if let Some(kh) = limon_char_to_unicode(c) {
            out.push_str(kh);
        } else {
            out.push(c);
        }
        i += 1;
    }

    out
}

/// Map Limon consonant key to Khmer Unicode consonant.
fn limon_char_to_consonant(c: char) -> Option<&'static str> {
    match c {
        'k' => Some("\u{1780}"), // ក
        'K' => Some("\u{1781}"), // ខ
        'c' => Some("\u{1782}"), // គ
        'C' => Some("\u{1783}"), // ឃ
        'g' => Some("\u{1784}"), // ង
        'j' => Some("\u{1785}"), // ច
        'q' => Some("\u{1786}"), // ឆ
        'Z' => Some("\u{1787}"), // ជ
        'Q' => Some("\u{1788}"), // ឈ
        'N' => Some("\u{1789}"), // ញ
        'd' => Some("\u{178A}"), // ដ
        'D' => Some("\u{178B}"), // ឋ
        'f' => Some("\u{178C}"), // ឌ
        'F' => Some("\u{178D}"), // ឍ
        'n' => Some("\u{178E}"), // ណ
        't' => Some("\u{178F}"), // ត
        'T' => Some("\u{1790}"), // ថ
        'G' => Some("\u{1792}"), // ធ
        'm' => Some("\u{1793}"), // ន
        'b' => Some("\u{1794}"), // ប
        'B' => Some("\u{1795}"), // ផ
        'p' => Some("\u{1796}"), // ព
        'P' => Some("\u{1797}"), // ភ
        'M' => Some("\u{1798}"), // ម
        'y' => Some("\u{1799}"), // យ
        'r' => Some("\u{179A}"), // រ
        'l' => Some("\u{179B}"), // ល
        'v' => Some("\u{179C}"), // វ
        's' => Some("\u{179F}"), // ស
        'h' => Some("\u{17A0}"), // ហ
        'L' => Some("\u{17A1}"), // ឡ
        'a' => Some("\u{17A2}"), // អ
        _ => None,
    }
}

/// Map generic Limon characters (vowels, signs, digits, punctuation) to Khmer Unicode.
fn limon_char_to_unicode(c: char) -> Option<&'static str> {
    if let Some(cons) = limon_char_to_consonant(c) {
        return Some(cons);
    }
    match c {
        'A' => Some("\u{17B6}"), // ា
        'i' => Some("\u{17B7}"), // ិ
        'I' => Some("\u{17B8}"), // ី
        'w' => Some("\u{17B9}"), // ឹ
        'W' => Some("\u{17BA}"), // ឺ
        'u' => Some("\u{17BB}"), // ុ
        'U' => Some("\u{17BC}"), // ូ
        'Y' => Some("\u{17BD}"), // ួ
        'S' => Some("\u{17C6}"), // ំ
        'H' => Some("\u{17C7}"), // ះ
        'R' => Some("\u{17C8}"), // ៈ
        '[' => Some("\u{17C9}"), // ៉
        ']' => Some("\u{17CA}"), // ៊
        '{' => Some("\u{17CB}"), // ់
        '}' => Some("\u{17CD}"), // ៍
        '~' => Some("\u{17CE}"), // ៎
        '!' => Some("\u{17D7}"), // ៗ
        '.' => Some("\u{17D4}"), // ។
        '?' => Some("\u{17D5}"), // ៕
        ':' => Some("\u{17D6}"), // ៖
        '0' => Some("\u{17E0}"), // ០
        '1' => Some("\u{17E1}"), // ១
        '2' => Some("\u{17E2}"), // ២
        '3' => Some("\u{17E3}"), // ៣
        '4' => Some("\u{17E4}"), // ៤
        '5' => Some("\u{17E5}"), // ៥
        '6' => Some("\u{17E6}"), // ៦
        '7' => Some("\u{17E7}"), // ៧
        '8' => Some("\u{17E8}"), // ៨
        '9' => Some("\u{17E9}"), // ៩
        _ => None,
    }
}

/// Converts Khmer Unicode text back to Limon ASCII format.
pub fn unicode_to_limon(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let c = chars[i];

        // Check if current is a consonant followed by pre-vowels like េ, ែ, ោ, etc.
        let is_khmer_consonant = ('\u{1780}'..='\u{17A2}').contains(&c);
        if is_khmer_consonant {
            let cons_char = unicode_char_to_limon(c);
            let mut sub_limon = String::new();
            let mut vowel_pre = None;
            let mut vowel_post = None;

            let mut j = i + 1;
            // Check for coeng subconsonants
            while j + 1 < len && chars[j] == '\u{17D2}' {
                sub_limon.push('x');
                sub_limon.push_str(unicode_char_to_limon(chars[j + 1]));
                j += 2;
            }

            // Check for vowels
            if j < len {
                match chars[j] {
                    '\u{17C1}' => { vowel_pre = Some("e"); j += 1; } // េ
                    '\u{17C2}' => { vowel_pre = Some("E"); j += 1; } // ែ
                    '\u{17C3}' => { vowel_pre = Some("o"); j += 1; } // ៃ
                    '\u{17C4}' => { vowel_pre = Some("e"); vowel_post = Some("A"); j += 1; } // ោ
                    '\u{17C5}' => { vowel_pre = Some("O"); j += 1; } // ៅ
                    '\u{17BE}' => { vowel_pre = Some("e"); vowel_post = Some("I"); j += 1; } // ើ
                    '\u{17BF}' => { vowel_pre = Some("e"); vowel_post = Some("W"); j += 1; } // ឿ
                    '\u{17C0}' => { vowel_pre = Some("e"); vowel_post = Some("a"); j += 1; } // ៀ
                    _ => {}
                }
            }

            // Output in Limon visual order: Pre-vowel + Consonant + Subconsonants + Post-vowel
            if let Some(pv) = vowel_pre {
                out.push_str(pv);
            }
            out.push_str(cons_char);
            out.push_str(&sub_limon);
            if let Some(post) = vowel_post {
                out.push_str(post);
            }
            i = j;
            continue;
        }

        // Standard character
        out.push_str(unicode_char_to_limon(c));
        i += 1;
    }

    out
}

fn unicode_char_to_limon(c: char) -> &'static str {
    match c {
        '\u{1780}' => "k", // ក
        '\u{1781}' => "K", // ខ
        '\u{1782}' => "c", // គ
        '\u{1783}' => "C", // ឃ
        '\u{1784}' => "g", // ង
        '\u{1785}' => "j", // ច
        '\u{1786}' => "q", // ឆ
        '\u{1787}' => "Z", // ជ
        '\u{1788}' => "Q", // ឈ
        '\u{1789}' => "N", // ញ
        '\u{178A}' => "d", // ដ
        '\u{178B}' => "D", // ឋ
        '\u{178C}' => "f", // ឌ
        '\u{178D}' => "F", // ឍ
        '\u{178E}' => "n", // ណ
        '\u{178F}' => "t", // ត
        '\u{1790}' => "T", // ថ
        '\u{1791}' => "T", // ទ
        '\u{1792}' => "G", // ធ
        '\u{1793}' => "m", // ន
        '\u{1794}' => "b", // ប
        '\u{1795}' => "B", // ផ
        '\u{1796}' => "p", // ព
        '\u{1797}' => "P", // ភ
        '\u{1798}' => "M", // ម
        '\u{1799}' => "y", // យ
        '\u{179A}' => "r", // រ
        '\u{179B}' => "l", // ល
        '\u{179C}' => "v", // វ
        '\u{179F}' => "s", // ស
        '\u{17A0}' => "h", // ហ
        '\u{17A1}' => "L", // ឡ
        '\u{17A2}' => "a", // អ
        '\u{17B6}' => "A", // ា
        '\u{17B7}' => "i", // ិ
        '\u{17B8}' => "I", // ី
        '\u{17B9}' => "w", // ឹ
        '\u{17BA}' => "W", // ឺ
        '\u{17BB}' => "u", // ុ
        '\u{17BC}' => "U", // ូ
        '\u{17BD}' => "Y", // ួ
        '\u{17C6}' => "S", // ំ
        '\u{17C7}' => "H", // ះ
        '\u{17C8}' => "R", // ៈ
        '\u{17C9}' => "[", // ៉
        '\u{17CA}' => "]", // ៊
        '\u{17CB}' => "{", // ់
        '\u{17CD}' => "}", // ៍
        '\u{17CE}' => "~", // ៎
        '\u{17D7}' => "!", // ៗ
        '\u{17D4}' => ".", // ។
        '\u{17D5}' => "?", // ៕
        '\u{17D6}' => ":", // ៖
        '\u{17E0}' => "0", // ០
        '\u{17E1}' => "1", // ១
        '\u{17E2}' => "2", // ២
        '\u{17E3}' => "3", // ៣
        '\u{17E4}' => "4", // ៤
        '\u{17E5}' => "5", // ៥
        '\u{17E6}' => "6", // ៦
        '\u{17E7}' => "7", // ៧
        '\u{17E8}' => "8", // ៨
        '\u{17E9}' => "9", // ៩
        _ => "",
    }
}

/// Heuristic detector that returns `true` when `input` looks like legacy Limon
/// ASCII-encoded Khmer text rather than normal English or Khmer Unicode.
pub fn looks_like_limon(input: &str) -> bool {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Already contains Khmer Unicode characters → not legacy Limon.
    if trimmed.chars().any(|c| ('\u{1780}'..='\u{17FF}').contains(&c)) {
        return false;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut score: i32 = 0;

    // 1. Limon subconsonant marker `x` immediately between two ASCII letters (e.g. `kxt`, `sxm`).
    for w in chars.windows(3) {
        if w[1] == 'x' && w[0].is_ascii_alphabetic() && w[2].is_ascii_alphabetic() {
            score += 4;
        }
    }

    // 2. Mid-word uppercase vowel/diacritic letters characteristic of Limon (`kA`, `sI`, `mU`, `eR`, `Ek`).
    for w in chars.windows(2) {
        if w[0].is_ascii_lowercase() && matches!(w[1], 'A' | 'I' | 'U' | 'Y' | 'E' | 'R' | 'M' | 'H' | 'W' | 'F' | 'J') {
            score += 3;
        }
        if matches!(w[0], 'e' | 'E') && w[1].is_ascii_uppercase() && matches!(w[1], 'K' | 'C' | 'T' | 'N' | 'P' | 'B' | 'R' | 'S' | 'G' | 'D' | 'V') {
            score += 3;
        }
    }

    // 3. Limon-specific punctuation/diacritic keys attached to ASCII letters (`]`, `[`, `;`, `'`, `:`, `}`).
    for w in chars.windows(2) {
        if w[0].is_ascii_alphabetic() && matches!(w[1], ']' | '[' | ';' | '\'' | ':' | '}' | '{') {
            score += 3;
        }
    }

    // 4. Limon pre-vowel + consonant + post-vowel combos (`ekA`, `ekI`, `esA`, `erA`).
    for w in chars.windows(3) {
        if w[0] == 'e' && w[1].is_ascii_alphabetic() && matches!(w[2], 'A' | 'I' | 'a' | 'i') {
            score += 3;
        }
    }

    // Require a clear signal so ordinary English words never false-positive.
    score >= 3
}

fn enabled(s: &Session) -> std::result::Result<(), String> {
    let d = s.active().ok_or("no document open")?;
    let layer_id = d.active_layer.ok_or("no layer selected")?;
    let layer = d.doc.layer(layer_id).ok_or("layer not found")?;
    if !matches!(layer.content, LayerContent::Text(_)) {
        return Err("selected layer is not a text layer".into());
    }
    Ok(())
}

fn run_limon_to_unicode(s: &mut Session, p: &Value) -> Result<Value> {
    let id = layer_param(s, p)?;
    let old_text = {
        let doc = &s.active().ok_or(EngineError::NoDocument)?.doc;
        let layer = doc.layer(id).ok_or(EngineError::NoLayer(id))?;
        match &layer.content {
            LayerContent::Text(t) => t.text.clone(),
            _ => return Err(EngineError::Other("not a text layer".into())),
        }
    };

    let converted = limon_to_unicode(&old_text);
    s.execute("type.edit", json!({"layer": id, "text": converted}))?;
    Ok(json!({"layer": id, "converted": true}))
}

fn run_auto_convert_limon(s: &mut Session, p: &Value) -> Result<Value> {
    let id = layer_param(s, p)?;
    let old_text = {
        let doc = &s.active().ok_or(EngineError::NoDocument)?.doc;
        let layer = doc.layer(id).ok_or(EngineError::NoLayer(id))?;
        match &layer.content {
            LayerContent::Text(t) => t.text.clone(),
            _ => return Err(EngineError::Other("not a text layer".into())),
        }
    };

    if !looks_like_limon(&old_text) {
        return Ok(json!({"layer": id, "detected": false, "converted": false}));
    }

    let converted = limon_to_unicode(&old_text);
    s.execute("type.edit", json!({"layer": id, "text": converted}))?;
    Ok(json!({"layer": id, "detected": true, "converted": true}))
}

fn run_unicode_to_limon(s: &mut Session, p: &Value) -> Result<Value> {
    let id = layer_param(s, p)?;
    let old_text = {
        let doc = &s.active().ok_or(EngineError::NoDocument)?.doc;
        let layer = doc.layer(id).ok_or(EngineError::NoLayer(id))?;
        match &layer.content {
            LayerContent::Text(t) => t.text.clone(),
            _ => return Err(EngineError::Other("not a text layer".into())),
        }
    };

    let converted = unicode_to_limon(&old_text);
    s.execute("type.edit", json!({"layer": id, "text": converted}))?;
    Ok(json!({"layer": id, "converted": true}))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "type.limonToUnicode",
            label: "Convert Limon to Khmer Unicode",
            menu: &["Type", "Khmer Typography"],
            shortcut: None,
            params: r#"{"layer":id?} → converts active Text layer's Limon ASCII text into Khmer Unicode"#,
            enabled,
            run: run_limon_to_unicode,
            journal: true,
        },
        CommandSpec {
            id: "type.autoConvertLimon",
            label: "Auto-Detect & Convert Limon to Unicode",
            menu: &["Type", "Khmer Typography"],
            shortcut: None,
            params: r#"{"layer":id?} → automatically detects legacy Limon text and converts it to Khmer Unicode"#,
            enabled,
            run: run_auto_convert_limon,
            journal: true,
        },
        CommandSpec {
            id: "type.unicodeToLimon",
            label: "Convert Khmer Unicode to Limon",
            menu: &["Type", "Khmer Typography"],
            shortcut: None,
            params: r#"{"layer":id?} → converts active Text layer's Khmer Unicode into Limon ASCII format"#,
            enabled,
            run: run_unicode_to_limon,
            journal: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_limon_consonants() {
        assert_eq!(limon_to_unicode("k"), "ក");
        assert_eq!(limon_to_unicode("kA"), "កា");
        assert_eq!(limon_to_unicode("ki"), "កិ");
        assert_eq!(limon_to_unicode("kI"), "កី");
    }

    #[test]
    fn test_limon_pre_vowels() {
        assert_eq!(limon_to_unicode("ek"), "កេ");
        assert_eq!(limon_to_unicode("Ek"), "កែ");
        assert_eq!(limon_to_unicode("ekA"), "កោ");
    }

    #[test]
    fn test_limon_subconsonants() {
        assert_eq!(limon_to_unicode("kxk"), "ក្ក");
        assert_eq!(limon_to_unicode("kxt"), "ក្ត");
    }

    #[test]
    fn test_looks_like_limon_detection() {
        assert!(looks_like_limon("sYrIsxTI"));
        assert!(looks_like_limon("kxt ekA"));
        assert!(looks_like_limon("pxrH"));
        assert!(!looks_like_limon("Hello World 2026"));
        assert!(!looks_like_limon("AngkorPix Studio"));
        assert!(!looks_like_limon("សួស្តីកម្ពុជា"));
        assert!(!looks_like_limon(""));
    }
}
