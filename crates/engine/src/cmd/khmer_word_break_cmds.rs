//! Khmer Word Breaking & Syllable Segmentation
//! Inserts Zero-Width Spaces (`\u{200B}`) at legitimate Khmer word and syllable boundaries
//! so that text wrapping in Paragraph / Area text boxes breaks gracefully without
//! splitting consonants, clusters, or words in the middle.
//!
//! Provides commands:
//! - `type.khmerWordBreak`: Inserts zero-width spaces into active text layer or given string.
//! - `type.khmerStripWordBreak`: Strips zero-width spaces from active text layer or given string.

use photocraft_doc::LayerContent;
use serde_json::{Value, json};

use crate::commands::{CommandSpec, layer_param};
use crate::{EngineError, Result, Session};

/// Zero-width space character used for Unicode line breaking without visible spacing.
pub const ZWSP: char = '\u{200B}';

/// Khmer character classifier
#[inline]
pub fn is_khmer_consonant(c: char) -> bool {
    ('\u{1780}'..='\u{17A2}').contains(&c)
}

#[inline]
pub fn is_khmer_independent_vowel(c: char) -> bool {
    ('\u{17A3}'..='\u{17B3}').contains(&c)
}

#[inline]
pub fn is_khmer_dependent_vowel(c: char) -> bool {
    ('\u{17B6}'..='\u{17C5}').contains(&c)
}

#[inline]
pub fn is_khmer_diacritic(c: char) -> bool {
    ('\u{17C6}'..='\u{17D1}').contains(&c) || c == '\u{17D3}'
}

#[inline]
pub fn is_khmer_coeng(c: char) -> bool {
    c == '\u{17D2}'
}

#[inline]
pub fn is_khmer_digit(c: char) -> bool {
    ('\u{17E0}'..='\u{17E9}').contains(&c)
}

#[inline]
pub fn is_khmer_sign_or_punct(c: char) -> bool {
    ('\u{17D4}'..='\u{17DA}').contains(&c) || c == '\u{17DB}'
}

#[inline]
pub fn is_khmer_char(c: char) -> bool {
    ('\u{1780}'..='\u{17FF}').contains(&c)
}

/// Common Khmer prefix words / compound elements that should preferably keep
/// boundaries cleanly placed (e.g. ការ-, ភាព-, អ្នក-, etc.).
const KHMER_PREFIX_WORDS: &[&str] = &[
    "ការ", "ភាព", "អ្នក", "មិន", "កុំ", "ប្រ", "អនុ", "វិទ្យា", "សង្គម",
    "ប្រទេស", "រដ្ឋ", "ក្រសួង", "សាលា", "រាជធានី", "ខេត្ត", "ស្រុក", "ឃុំ", "ភូមិ",
    "សម្លៀកបំពាក់", "ភាសាខ្មែរ", "ព្រះរាជាណាចក្រកម្ពុជា",
];

/// Segments Khmer text by inserting Zero-Width Space (`\u{200B}`) at syllable
/// and word boundaries. Non-Khmer text and existing spaces/ZWSP are preserved.
pub fn khmer_word_break(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + input.len() / 4);
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();

    if len == 0 {
        return out;
    }

    let mut i = 0;
    while i < len {
        let c = chars[i];

        // If not a Khmer char, copy verbatim
        if !is_khmer_char(c) {
            out.push(c);
            i += 1;
            continue;
        }

        // Check if there's a known prefix compound word at current position
        let mut matched_prefix_len = 0;
        let remaining_str: String = chars[i..].iter().collect();
        for &prefix in KHMER_PREFIX_WORDS {
            if remaining_str.starts_with(prefix) {
                matched_prefix_len = prefix.chars().count();
                break;
            }
        }

        if matched_prefix_len > 0 {
            // Append the prefix word
            for _ in 0..matched_prefix_len {
                out.push(chars[i]);
                i += 1;
            }
            // If the next character is another Khmer consonant/vowel, insert ZWSP
            if i < len && (is_khmer_consonant(chars[i]) || is_khmer_independent_vowel(chars[i])) && chars[i] != ZWSP && !chars[i].is_whitespace() {
                out.push(ZWSP);
            }
            continue;
        }

        // Regular syllable parse:
        // A Khmer syllable starts with a base consonant or independent vowel.
        out.push(c);
        i += 1;

        // Consume cluster components:
        // 1. Optional Coeng + Sub-consonants (can have up to 2 sub-consonants)
        // 2. Optional Dependent Vowels
        // 3. Optional Diacritics / Bantoc / Samyok Sannya
        while i < len {
            let next_c = chars[i];

            if is_khmer_coeng(next_c) {
                out.push(next_c);
                i += 1;
                // Next character after Coeng is part of this cluster
                if i < len {
                    out.push(chars[i]);
                    i += 1;
                }
                continue;
            }

            if is_khmer_dependent_vowel(next_c) || is_khmer_diacritic(next_c) {
                out.push(next_c);
                i += 1;
                continue;
            }

            // End of this syllable
            break;
        }

        // After completing a syllable, check if next character begins another syllable
        if i < len {
            let next_c = chars[i];
            if (is_khmer_consonant(next_c) || is_khmer_independent_vowel(next_c))
                && next_c != ZWSP
                && !next_c.is_whitespace()
                && !is_khmer_sign_or_punct(next_c)
            {
                // Prevent duplicate ZWSP
                if !out.ends_with(ZWSP) && !out.ends_with(' ') {
                    out.push(ZWSP);
                }
            }
        }
    }

    out
}

/// Strips all Zero-Width Spaces (`\u{200B}`) from text.
pub fn khmer_strip_word_break(input: &str) -> String {
    input.chars().filter(|&c| c != ZWSP).collect()
}

/// Engine command `type.khmerWordBreak`
fn cmd_khmer_word_break(s: &mut Session, p: &Value) -> Result<Value> {
    // If explicit "text" string param is provided, return transformed text directly
    if let Some(txt) = p.get("text").and_then(Value::as_str) {
        let broken = khmer_word_break(txt);
        return Ok(json!({ "text": broken }));
    }

    let d = s.active().ok_or(EngineError::NoDocument)?;
    let id = if p.get("layer").is_some() {
        layer_param(s, p)?
    } else {
        d.active_layer.ok_or(EngineError::NoLayer(photocraft_doc::LayerId(0)))?
    };

    let old_text = {
        let l = d.doc.layer(id).ok_or(EngineError::NoLayer(id))?;
        match &l.content {
            LayerContent::Text(t) => t.text.clone(),
            _ => return Err(EngineError::Other("Layer is not a text layer".into())),
        }
    };

    let new_text = khmer_word_break(&old_text);

    s.edit("Khmer Word Break", |doc, _| {
        let l = doc.layer_mut(id).ok_or(EngineError::NoLayer(id))?;
        if let LayerContent::Text(ref mut t) = l.content {
            t.text = new_text.clone();
        }
        Ok(())
    })?;

    Ok(json!({
        "layer": id.0,
        "old_length": old_text.chars().count(),
        "new_length": new_text.chars().count(),
    }))
}

/// Engine command `type.khmerStripWordBreak`
fn cmd_khmer_strip_word_break(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(txt) = p.get("text").and_then(Value::as_str) {
        let stripped = khmer_strip_word_break(txt);
        return Ok(json!({ "text": stripped }));
    }

    let d = s.active().ok_or(EngineError::NoDocument)?;
    let id = if p.get("layer").is_some() {
        layer_param(s, p)?
    } else {
        d.active_layer.ok_or(EngineError::NoLayer(photocraft_doc::LayerId(0)))?
    };

    let old_text = {
        let l = d.doc.layer(id).ok_or(EngineError::NoLayer(id))?;
        match &l.content {
            LayerContent::Text(t) => t.text.clone(),
            _ => return Err(EngineError::Other("Layer is not a text layer".into())),
        }
    };

    let new_text = khmer_strip_word_break(&old_text);

    s.edit("Strip Khmer Word Breaks", |doc, _| {
        let l = doc.layer_mut(id).ok_or(EngineError::NoLayer(id))?;
        if let LayerContent::Text(ref mut t) = l.content {
            t.text = new_text.clone();
        }
        Ok(())
    })?;

    Ok(json!({
        "layer": id.0,
        "old_length": old_text.chars().count(),
        "new_length": new_text.chars().count(),
    }))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        crate::commands::CommandSpec {
            id: "type.khmerWordBreak",
            label: "Khmer Word Break (កាត់ពាក្យខ្មែរ)",
            menu: &["Type", "Language"],
            shortcut: None,
            params: r##"{"layer":id?,"text":str?} -> {layer?,text?}"##,
            enabled: crate::cmd::has_doc,
            run: cmd_khmer_word_break,
            journal: true,
        },
        crate::commands::CommandSpec {
            id: "type.khmerStripWordBreak",
            label: "Strip Khmer Word Break (ដកការកាត់ពាក្យ)",
            menu: &["Type", "Language"],
            shortcut: None,
            params: r##"{"layer":id?,"text":str?} -> {layer?,text?}"##,
            enabled: crate::cmd::has_doc,
            run: cmd_khmer_strip_word_break,
            journal: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_khmer_word_break_basic() {
        let text = "ភាសាខ្មែរ";
        let res = khmer_word_break(text);
        assert!(res.contains(ZWSP), "Should contain ZWSP between syllables/words");
        assert_eq!(khmer_strip_word_break(&res), text);
    }

    #[test]
    fn test_khmer_word_break_coeng_preserved() {
        // "សម្លៀកបំពាក់" (clothes) has Coeng Lo \u{17D2}\u{179B}
        let text = "សម្លៀកបំពាក់";
        let res = khmer_word_break(text);
        // The subconsonant must NOT be separated from base consonant by ZWSP
        assert!(!res.contains("\u{17D2}\u{200B}"), "Coeng should never be separated from sub-consonant");
        assert_eq!(khmer_strip_word_break(&res), text);
    }

    #[test]
    fn test_khmer_word_break_mixed_latin() {
        let text = "PhotoCraft ភាសាខ្មែរ 2026";
        let res = khmer_word_break(text);
        assert!(res.starts_with("PhotoCraft "), "Latin text must remain untouched");
        assert!(res.ends_with(" 2026"), "Numbers must remain untouched");
        assert_eq!(khmer_strip_word_break(&res), text);
    }
}
