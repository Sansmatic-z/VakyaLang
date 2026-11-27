// आत्मलिपि — Rust port of `atmalipi/src/engine.py`.
//
// AtmaLipi attaches consciousness metadata to values: an emotional tag
// (भाव) and a cognitive-state tag (अवस्था). This module mirrors the Python
// tables and the exact output formats ("tag (ENGLISH)", "आनन्द → JOY", and
// the AtmaValue string form `value {BHAV} [AVASTHA] → "note"`).

use std::cell::RefCell;
use std::rc::Rc;

use crate::vm::{Value, VmError};

/// Shared handle for an AtmaValue living inside `Value::Atma`.
pub type AtmaHandle = Rc<RefCell<AtmaValueState>>;

#[derive(Debug, Clone)]
pub struct AtmaValueState {
    pub value: Value,
    pub bhav: Option<String>,
    pub avastha: Option<String>,
    pub note: Option<String>,
}

impl AtmaValueState {
    /// Python `AtmaValue.__str__`: value {BHAV} [AVASTHA] → "note".
    pub fn to_display(&self) -> String {
        let mut parts = vec![self.value.stringify()];
        if let Some(bhav) = &self.bhav {
            parts.push(format!("{{{bhav}}}"));
        }
        if let Some(avastha) = &self.avastha {
            parts.push(format!("[{avastha}]"));
        }
        if let Some(note) = &self.note {
            parts.push(format!("→ \"{note}\""));
        }
        parts.join(" ")
    }

    /// Python `AtmaValue.to_dict` — insertion-ordered pair list.
    pub fn to_dict_pairs(&self) -> Vec<(Value, Value)> {
        let null = || Value::Null;
        vec![
            (Value::Str("मूल्य".to_string()), self.value.clone()),
            (Value::Str("भाव".to_string()), self.bhav.clone().map_or_else(null, Value::Str)),
            (Value::Str("अवस्था".to_string()), self.avastha.clone().map_or_else(null, Value::Str)),
            (Value::Str("टिप्पणी".to_string()), self.note.clone().map_or_else(null, Value::Str)),
        ]
    }
}

/// Emotional states (भाव) in the Python dict's insertion order.
pub const BHAV: &[(&str, &str)] = &[
    ("आनन्द", "JOY"),
    ("शान्त", "CALM"),
    ("उत्साह", "ENTHUSIASM"),
    ("कृतज्ञता", "GRATITUDE"),
    ("प्रेम", "LOVE"),
    ("जिज्ञासा", "CURIOSITY"),
    ("विस्मय", "WONDER"),
    ("शक्ति", "STRENGTH"),
    ("तटस्थ", "NEUTRAL"),
    ("केन्द्रित", "FOCUSED"),
    ("सजग", "ALERT"),
    ("दुःख", "GRIEF"),
    ("भय", "FEAR"),
    ("क्रोध", "ANGER"),
    ("भ्रम", "CONFUSION"),
    ("थकान", "FATIGUE"),
];

/// Cognitive states (अवस्था) in the Python dict's insertion order.
pub const AVASTHA: &[(&str, &str)] = &[
    ("स्वयं_बोध", "SELF_AWARE"),
    ("सीख_रहा", "LEARNING"),
    ("प्रश्न", "QUESTIONING"),
    ("चिंतन", "REFLECTING"),
    ("निर्णय", "DECIDING"),
    ("सृजन", "CREATING"),
    ("विश्लेषण", "ANALYSING"),
    ("ध्यान", "MEDITATING"),
    ("स्मृति", "REMEMBERING"),
    ("कल्पना", "IMAGINING"),
];

/// Python `read_bhav`: Sanskrit → "tag (ENGLISH)" or English → "sanskrit (ENGLISH)".
pub fn read_bhav(tag: &str) -> String {
    if let Some((sanskrit, english)) = BHAV.iter().find(|(key, _)| *key == tag) {
        return format!("{sanskrit} ({english})");
    }
    let upper = tag.to_uppercase();
    if let Some((sanskrit, english)) = BHAV.iter().find(|(_, key)| *key == upper) {
        return format!("{sanskrit} ({english})");
    }
    format!("अज्ञात भाव: {tag}")
}

/// Python `read_avastha`.
pub fn read_avastha(tag: &str) -> String {
    if let Some((sanskrit, english)) = AVASTHA.iter().find(|(key, _)| *key == tag) {
        return format!("{sanskrit} ({english})");
    }
    let upper = tag.to_uppercase();
    if let Some((sanskrit, english)) = AVASTHA.iter().find(|(_, key)| *key == upper) {
        return format!("{sanskrit} ({english})");
    }
    format!("अज्ञात अवस्था: {tag}")
}

/// Python `सभी_भाव`: list of "आनन्द → JOY" strings.
pub fn all_bhav() -> Vec<Value> {
    BHAV
        .iter()
        .map(|(sanskrit, english)| Value::Str(format!("{sanskrit} → {english}")))
        .collect()
}

/// Python `सभी_अवस्था`.
pub fn all_avastha() -> Vec<Value> {
    AVASTHA
        .iter()
        .map(|(sanskrit, english)| Value::Str(format!("{sanskrit} → {english}")))
        .collect()
}

/// Wrap a value with AtmaLipi metadata (Python `AtmaLipiEngine.wrap`).
/// The engine keeps per-VM history in `Vm::atma_history`.
pub fn wrap(vm: &mut crate::vm::Vm, value: Value, bhav: Option<String>, avastha: Option<String>, note: Option<String>) -> Value {
    let state = AtmaValueState { value, bhav, avastha, note };
    let handle: AtmaHandle = Rc::new(RefCell::new(state));
    vm.atma_history.push(handle.clone());
    Value::Atma(handle)
}

/// Python `_atma_wrap` builds `AtmaValue(val, bhav, avastha)` (note ignored).
pub fn wrap_ignoring_note(vm: &mut crate::vm::Vm, args: &[Value]) -> Result<Value, VmError> {
    let value = args.first().cloned().unwrap_or(Value::Null);
    let bhav = optional_str(args.get(1))?;
    let avastha = optional_str(args.get(2))?;
    Ok(wrap(vm, value, bhav, avastha, None))
}

fn optional_str(value: Option<&Value>) -> Result<Option<String>, VmError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(other) => {
            let text = other.stringify();
            if text.is_empty() {
                // Python passes the object itself; an empty string tag still
                // renders as an empty `{}` — keep it faithful.
                Ok(Some(text))
            } else {
                Ok(Some(text))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_bhav_matches_python_formats() {
        assert_eq!(read_bhav("शान्त"), "शान्त (CALM)");
        assert_eq!(read_bhav("JOY"), "आनन्द (JOY)");
        assert_eq!(read_bhav("अज्ञात_xyz"), "अज्ञात भाव: अज्ञात_xyz");
        assert_eq!(read_avastha("सीख_रहा"), "सीख_रहा (LEARNING)");
    }

    #[test]
    fn display_format_matches_python_str() {
        let state = AtmaValueState {
            value: Value::Str("शांत है".to_string()),
            bhav: Some("शान्त".to_string()),
            avastha: Some("स्वयं_बोध".to_string()),
            note: Some("note".to_string()),
        };
        assert_eq!(state.to_display(), "शांत है {शान्त} [स्वयं_बोध] → \"note\"");
    }
}
