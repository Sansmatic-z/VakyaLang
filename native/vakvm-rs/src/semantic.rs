// गूढार्थ — Rust port of `runtime/src/semantic_guards.py`.
//
// Dharma value validators, karaka (semantic role) signature builders and
// the Nyaya syllogism checker. Every returned report is an ordered pair list
// so dict rendering matches the Python implementation's key order exactly.

use std::cell::RefCell;
use std::rc::Rc;

use crate::vm::{Value, VmError};

const ESSENCE_ALIASES: &[(&str, &str)] = &[
    ("संख्या", "संख्या"),
    ("number", "संख्या"),
    ("numeric", "संख्या"),
    ("तार", "तार"),
    ("string", "तार"),
    ("text", "तार"),
    ("सूची", "सूची"),
    ("list", "सूची"),
    ("collection", "सूची"),
    ("शब्दकोश", "शब्दकोश"),
    ("dict", "शब्दकोश"),
    ("mapping", "शब्दकोश"),
    ("तर्क", "तर्क"),
    ("bool", "तर्क"),
    ("boolean", "तर्क"),
    ("रिक्त", "रिक्त"),
    ("null", "रिक्त"),
    ("none", "रिक्त"),
    ("वस्तु", "वस्तु"),
    ("object", "वस्तु"),
];

const PROPERTY_ALIASES: &[(&str, &str)] = &[
    ("धनात्मक", "धनात्मक"),
    ("positive", "धनात्मक"),
    ("अधनात्मक", "अधनात्मक"),
    ("nonnegative", "अधनात्मक"),
    ("non_negative", "अधनात्मक"),
    ("ऋणात्मक", "ऋणात्मक"),
    ("negative", "ऋणात्मक"),
    ("रिक्त_नहीं", "रिक्त_नहीं"),
    ("nonempty", "रिक्त_नहीं"),
    ("non_empty", "रिक्त_नहीं"),
    ("सम", "सम"),
    ("even", "सम"),
    ("विषम", "विषम"),
    ("odd", "विषम"),
    ("सत्य", "सत्य"),
    ("truthy", "सत्य"),
];

const ROLE_ALIASES: &[(&str, &str)] = &[
    ("कर्ता", "कर्ता"),
    ("karta", "कर्ता"),
    ("agent", "कर्ता"),
    ("कर्म", "कर्म"),
    ("karma", "कर्म"),
    ("object", "कर्म"),
    ("करण", "करण"),
    ("karana", "करण"),
    ("instrument", "करण"),
    ("अधिकरण", "अधिकरण"),
    ("adhikarana", "अधिकरण"),
    ("location", "अधिकरण"),
    ("सम्प्रदान", "सम्प्रदान"),
    ("sampradana", "सम्प्रदान"),
    ("recipient", "सम्प्रदान"),
    ("अपादान", "अपादान"),
    ("apadana", "अपादान"),
    ("source", "अपादान"),
    ("सम्बन्ध", "सम्बन्ध"),
    ("sambandha", "सम्बन्ध"),
    ("relation", "सम्बन्ध"),
];

fn guard_error(message: &str) -> VmError {
    // Python raises ValueError; the VM surfaces it as a runtime error.
    VmError::UnsupportedBuiltin(message.to_string())
}

/// Python `classify_padartha` — ontological category of a value.
pub fn classify_padartha(value: &Value) -> &'static str {
    match value {
        Value::Null => "अभाव",
        // Python `callable(value)` — functions/builtins/bound methods.
        Value::FunctionRef { .. } | Value::Builtin(_) | Value::BoundMethod { .. } => "कर्म",
        Value::Bool(_) => "गुण",
        _ => "द्रव्य",
    }
}

fn normalize_items(value: Option<&Value>) -> Vec<Value> {
    match value {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Tuple(items)) => items.clone(),
        Some(Value::List(items)) => items.borrow().clone(),
        Some(other) => vec![other.clone()],
    }
}

fn normalize_alias(value: Option<&Value>, aliases: &[(&str, &str)], kind: &str) -> Result<String, VmError> {
    let text = match value {
        None | Some(Value::Null) => return Err(guard_error(&format!("{kind} is required"))),
        Some(other) => other.stringify().trim().to_string(),
    };
    if text.is_empty() {
        return Err(guard_error(&format!("{kind} is required")));
    }
    let lowered = text.to_lowercase();
    Ok(aliases
        .iter()
        .find(|(key, _)| *key == lowered)
        .map(|(_, canonical)| canonical.to_string())
        .unwrap_or(text))
}

/// Python `_is_number`: int/float but NOT bool.
fn is_number(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Float(_))
}

fn essence_matches(essence: &str, value: &Value) -> bool {
    match essence {
        "संख्या" => is_number(value),
        "तार" => matches!(value, Value::Str(_)),
        // Python: list/tuple/set all count as सूची.
        "सूची" => matches!(value, Value::List(_) | Value::Tuple(_) | Value::Set(_)),
        "शब्दकोश" => matches!(value, Value::Dict(_)),
        "तर्क" => matches!(value, Value::Bool(_)),
        "रिक्त" => matches!(value, Value::Null),
        // वस्तु / unknown essences accept everything.
        _ => true,
    }
}

fn property_matches(prop: &str, value: &Value) -> bool {
    match prop {
        "धनात्मक" => match value {
            Value::Int(v) => *v > 0,
            Value::Float(v) => *v > 0.0,
            _ => false,
        },
        "अधनात्मक" => match value {
            Value::Int(v) => *v >= 0,
            Value::Float(v) => *v >= 0.0,
            _ => false,
        },
        "ऋणात्मक" => match value {
            Value::Int(v) => *v < 0,
            Value::Float(v) => *v < 0.0,
            _ => false,
        },
        "रिक्त_नहीं" => match value {
            Value::Str(text) => !text.is_empty(),
            Value::List(items) => !items.borrow().is_empty(),
            Value::Set(items) => !items.borrow().is_empty(),
            Value::Tuple(items) => !items.is_empty(),
            Value::Dict(items) => !items.borrow().is_empty(),
            _ => false, // Python: no __len__ → hasattr fails → False.
        },
        "सम" => matches!(value, Value::Int(v) if v % 2 == 0),
        "विषम" => matches!(value, Value::Int(v) if v % 2 == 1),
        "सत्य" => value.truthy(),
        _ => true,
    }
}

fn dict_get(value: &Value, key: &str) -> Option<Value> {
    match value {
        Value::Dict(items) => items
            .borrow()
            .iter()
            .find(|(entry_key, _)| entry_key.cmp_eq(&Value::Str(key.to_string())))
            .map(|(_, entry)| entry.clone()),
        _ => None,
    }
}

fn dict_contains(value: &Value, key: &str) -> bool {
    match value {
        Value::Dict(items) => items
            .borrow()
            .iter()
            .any(|(entry_key, _)| entry_key.cmp_eq(&Value::Str(key.to_string()))),
        _ => false,
    }
}

fn normalize_bool_value(value: Option<&Value>, default: bool) -> bool {
    match value {
        None | Some(Value::Null) => default,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Int(v)) => *v != 0,
        Some(Value::Float(v)) => *v != 0.0,
        Some(other) => {
            let text = other.stringify().trim().to_lowercase();
            match text.as_str() {
                "सत्य" | "true" | "yes" | "1" => true,
                "असत्य" | "false" | "no" | "0" => false,
                _ => default,
            }
        }
    }
}

fn build_dict(entries: Vec<(&str, Value)>) -> Value {
    Value::Dict(Rc::new(RefCell::new(
        entries
            .into_iter()
            .map(|(key, value)| (Value::Str(key.to_string()), value))
            .collect::<Vec<_>>(),
    )))
}

fn build_list_str(items: Vec<String>) -> Value {
    Value::List(Rc::new(RefCell::new(
        items.into_iter().map(Value::Str).collect::<Vec<_>>(),
    )))
}

// ── Dharma ───────────────────────────────────────────────────────────────────

/// Python `create_dharma_spec(name, essence, properties, operations, description)`.
pub fn create_dharma_spec(
    name: &Value,
    essence: &Value,
    properties: Option<&Value>,
    operations: Option<&Value>,
    description: &Value,
) -> Result<Value, VmError> {
    let spec_name = name.stringify().trim().to_string();
    if spec_name.is_empty() {
        return Err(guard_error("dharma name is required"));
    }
    let essence_name = normalize_alias(Some(essence), ESSENCE_ALIASES, "dharma essence")?;
    let props: Vec<String> = normalize_items(properties)
        .iter()
        .map(|item| normalize_alias(Some(item), PROPERTY_ALIASES, "dharma property"))
        .collect::<Result<Vec<_>, _>>()?;
    let ops: Vec<String> = normalize_items(operations)
        .iter()
        .map(|item| item.stringify())
        .collect();
    let description_text = description.stringify();

    Ok(build_dict(vec![
        ("नाम", Value::Str(spec_name.clone())),
        ("name", Value::Str(spec_name.clone())),
        ("सार", Value::Str(essence_name.clone())),
        ("essence", Value::Str(essence_name.clone())),
        ("गुण", build_list_str(props.clone())),
        ("properties", build_list_str(props)),
        ("क्रिया", build_list_str(ops.clone())),
        ("operations", build_list_str(ops)),
        ("विवरण", Value::Str(description_text.clone())),
        ("description", Value::Str(description_text)),
    ]))
}

/// DharmaSpec extracted from a spec dict (Python `DharmaSpec.from_value`).
struct DharmaSpec {
    name: String,
    essence: String,
    properties: Vec<String>,
}

fn dharma_spec_from_value(spec_value: &Value) -> Result<DharmaSpec, VmError> {
    if !matches!(spec_value, Value::Dict(_)) {
        return Err(guard_error("dharma specification must be a dictionary"));
    }
    let name_value = dict_get(spec_value, "नाम").or_else(|| dict_get(spec_value, "name"));
    let name = name_value.map_or_else(String::new, |v| v.stringify().trim().to_string());
    let essence_source = dict_get(spec_value, "सार").or_else(|| dict_get(spec_value, "essence"));
    let essence = normalize_alias(essence_source.as_ref(), ESSENCE_ALIASES, "dharma essence")?;
    let properties_source = dict_get(spec_value, "गुण").or_else(|| dict_get(spec_value, "properties"));
    let properties = normalize_items(properties_source.as_ref())
        .iter()
        .map(|item| normalize_alias(Some(item), PROPERTY_ALIASES, "dharma property"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(DharmaSpec { name, essence, properties })
}

/// Python `validate_dharma_value(spec, value)` — full report dict.
pub fn validate_dharma_value(spec_value: &Value, value: &Value) -> Result<Value, VmError> {
    let spec = dharma_spec_from_value(spec_value)?;
    if spec.name.is_empty() {
        return Err(guard_error("dharma name is required"));
    }
    let padartha = classify_padartha(value);

    let failure = |failed: Option<&str>, message: String| -> Value {
        build_dict(vec![
            ("मान्य", Value::Bool(false)),
            ("valid", Value::Bool(false)),
            ("संदेश", Value::Str(message.clone())),
            ("message", Value::Str(message)),
            ("धर्म", Value::Str(spec.name.clone())),
            ("dharma", Value::Str(spec.name.clone())),
            ("सार", Value::Str(spec.essence.clone())),
            ("essence", Value::Str(spec.essence.clone())),
            (
                "विफल_गुण",
                failed.map_or(Value::Null, |prop| Value::Str(prop.to_string())),
            ),
            (
                "failed_property",
                failed.map_or(Value::Null, |prop| Value::Str(prop.to_string())),
            ),
            ("पदार्थ", Value::Str(padartha.to_string())),
            ("padartha", Value::Str(padartha.to_string())),
        ])
    };

    if !essence_matches(&spec.essence, value) {
        return Ok(failure(
            None,
            format!("Value does not satisfy dharma essence '{}'", spec.essence),
        ));
    }
    for prop in &spec.properties {
        if !property_matches(prop, value) {
            return Ok(failure(
                Some(prop),
                format!("Value does not satisfy dharma property '{prop}'"),
            ));
        }
    }
    Ok(build_dict(vec![
        ("मान्य", Value::Bool(true)),
        ("valid", Value::Bool(true)),
        ("संदेश", Value::Str(format!("Value preserves dharma '{}'", spec.name))),
        ("message", Value::Str(format!("Value preserves dharma '{}'", spec.name))),
        ("धर्म", Value::Str(spec.name.clone())),
        ("dharma", Value::Str(spec.name.clone())),
        ("सार", Value::Str(spec.essence.clone())),
        ("essence", Value::Str(spec.essence.clone())),
        ("विफल_गुण", Value::Null),
        ("failed_property", Value::Null),
        ("पदार्थ", Value::Str(padartha.to_string())),
        ("padartha", Value::Str(padartha.to_string())),
    ]))
}

// ── Karaka ───────────────────────────────────────────────────────────────────

struct KarakaParamSpec {
    name: String,
    role: String,
    required: bool,
    default: Value,
}

impl KarakaParamSpec {
    fn from_value(value: &Value) -> Result<Self, VmError> {
        match value {
            Value::Dict(_) => {
                let name = dict_get(value, "नाम")
                    .or_else(|| dict_get(value, "name"))
                    .map_or_else(String::new, |v| v.stringify().trim().to_string());
                let role_source = dict_get(value, "भूमिका").or_else(|| dict_get(value, "role"));
                let role = normalize_alias(role_source.as_ref(), ROLE_ALIASES, "karaka role")?;
                let required_source = if dict_contains(value, "आवश्यक") {
                    dict_get(value, "आवश्यक")
                } else {
                    dict_get(value, "required")
                };
                let required = normalize_bool_value(required_source.as_ref(), true);
                let default_source = if dict_contains(value, "मूल") {
                    dict_get(value, "मूल")
                } else {
                    dict_get(value, "default")
                };
                let default = default_source.clone().unwrap_or(Value::Null);
                Ok(Self { name, role, required, default })
            }
            Value::List(items) if items.borrow().len() >= 2 => {
                let items = items.borrow();
                let name = items[0].stringify().trim().to_string();
                let role = normalize_alias(Some(&items[1]), ROLE_ALIASES, "karaka role")?;
                let required = if items.len() > 2 {
                    normalize_bool_value(Some(&items[2]), true)
                } else {
                    true
                };
                let default = items.get(3).cloned().unwrap_or(Value::Null);
                Ok(Self { name, role, required, default })
            }
            Value::Tuple(items) if items.len() >= 2 => {
                let name = items[0].stringify().trim().to_string();
                let role = normalize_alias(Some(&items[1]), ROLE_ALIASES, "karaka role")?;
                let required = if items.len() > 2 {
                    normalize_bool_value(Some(&items[2]), true)
                } else {
                    true
                };
                let default = items.get(3).cloned().unwrap_or(Value::Null);
                Ok(Self { name, role, required, default })
            }
            _ => Err(guard_error("karaka parameter must be a dict or tuple")),
        }
    }

    fn to_dict(&self) -> Value {
        build_dict(vec![
            ("नाम", Value::Str(self.name.clone())),
            ("name", Value::Str(self.name.clone())),
            ("भूमिका", Value::Str(self.role.clone())),
            ("role", Value::Str(self.role.clone())),
            ("आवश्यक", Value::Bool(self.required)),
            ("required", Value::Bool(self.required)),
            ("मूल", self.default.clone()),
            ("default", self.default.clone()),
        ])
    }
}

struct KarakaSignatureSpec {
    verb: String,
    params: Vec<KarakaParamSpec>,
}

impl KarakaSignatureSpec {
    fn from_value(value: &Value) -> Result<Self, VmError> {
        if !matches!(value, Value::Dict(_)) {
            return Err(guard_error("karaka signature must be a dictionary"));
        }
        let params_source = dict_get(value, "पैरामीटर").or_else(|| dict_get(value, "params"));
        let params = normalize_items(params_source.as_ref())
            .iter()
            .map(KarakaParamSpec::from_value)
            .collect::<Result<Vec<_>, _>>()?;
        let verb = dict_get(value, "क्रिया")
            .or_else(|| dict_get(value, "verb"))
            .map_or_else(String::new, |v| v.stringify().trim().to_string());
        Ok(Self { verb, params })
    }

    fn to_dict(&self) -> Value {
        let param_dicts: Vec<Value> = self.params.iter().map(|param| param.to_dict()).collect();
        let required_roles = build_list_str(
            self.params
                .iter()
                .filter(|param| param.required)
                .map(|param| param.role.clone())
                .collect(),
        );
        let optional_roles = build_list_str(
            self.params
                .iter()
                .filter(|param| !param.required)
                .map(|param| param.role.clone())
                .collect(),
        );
        build_dict(vec![
            ("क्रिया", Value::Str(self.verb.clone())),
            ("verb", Value::Str(self.verb.clone())),
            ("पैरामीटर", Value::List(Rc::new(RefCell::new(param_dicts.clone())))),
            ("params", Value::List(Rc::new(RefCell::new(param_dicts)))),
            ("आवश्यक_भूमिकाएँ", required_roles.clone()),
            ("required_roles", required_roles),
            ("वैकल्पिक_भूमिकाएँ", optional_roles.clone()),
            ("optional_roles", optional_roles),
        ])
    }
}

/// Python `build_karaka_signature(verb, params)`.
pub fn build_karaka_signature(verb: &Value, params: &Value) -> Result<Value, VmError> {
    let verb_text = verb.stringify().trim().to_string();
    if verb_text.is_empty() {
        return Err(guard_error("karaka verb is required"));
    }
    let parsed_params: Vec<KarakaParamSpec> = normalize_items(Some(params))
        .iter()
        .map(KarakaParamSpec::from_value)
        .collect::<Result<Vec<_>, _>>()?;
    if parsed_params.is_empty() {
        return Err(guard_error("karaka signature must declare at least one parameter"));
    }
    if parsed_params.iter().any(|param| param.name.is_empty()) {
        return Err(guard_error("karaka parameter name is required"));
    }
    let signature = KarakaSignatureSpec { verb: verb_text, params: parsed_params };
    Ok(signature.to_dict())
}

/// Python `validate_karaka_roles(signature, provided_roles)`.
pub fn validate_karaka_roles(signature_value: &Value, provided_roles: &Value) -> Result<Value, VmError> {
    let signature = KarakaSignatureSpec::from_value(signature_value)?;
    let provided = match provided_roles {
        Value::Dict(items) => items.borrow().clone(),
        _ => return Err(guard_error("provided roles must be a dictionary")),
    };

    let param_names: std::collections::BTreeSet<&String> = signature.params.iter().map(|p| &p.name).collect();
    let missing_roles: Vec<String> = signature
        .params
        .iter()
        .filter(|param| param.required && !provided.iter().any(|(key, _)| key.cmp_eq(&Value::Str(param.name.clone()))))
        .map(|param| param.role.clone())
        .collect();
    let unexpected_roles: Vec<String> = provided
        .iter()
        .filter(|(key, _)| match key {
            Value::Str(text) => !param_names.contains(text),
            _ => true,
        })
        .map(|(key, _)| key.stringify())
        .collect();
    let invalid_defaults: Vec<String> = signature
        .params
        .iter()
        .filter(|param| {
            param.required
                && provided
                    .iter()
                    .any(|(key, value)| key.cmp_eq(&Value::Str(param.name.clone())) && matches!(value, Value::Null))
        })
        .map(|param| param.role.clone())
        .collect();

    let (valid, message) = if !missing_roles.is_empty() {
        (false, format!("Missing required karaka roles: {}", missing_roles.join(", ")))
    } else if !unexpected_roles.is_empty() {
        (false, format!("Unexpected karaka parameters: {}", unexpected_roles.join(", ")))
    } else if !invalid_defaults.is_empty() {
        (false, format!("Karaka roles cannot be empty: {}", invalid_defaults.join(", ")))
    } else {
        (true, format!("Karaka signature '{}' validated", signature.verb))
    };

    let required_roles = build_list_str(
        signature
            .params
            .iter()
            .filter(|param| param.required)
            .map(|param| param.role.clone())
            .collect(),
    );
    let optional_roles = build_list_str(
        signature
            .params
            .iter()
            .filter(|param| !param.required)
            .map(|param| param.role.clone())
            .collect(),
    );
    Ok(build_dict(vec![
        ("मान्य", Value::Bool(valid)),
        ("valid", Value::Bool(valid)),
        ("संदेश", Value::Str(message.clone())),
        ("message", Value::Str(message)),
        ("क्रिया", Value::Str(signature.verb.clone())),
        ("verb", Value::Str(signature.verb.clone())),
        ("अनुपस्थित_भूमिकाएँ", build_list_str(missing_roles.clone())),
        ("missing_roles", build_list_str(missing_roles)),
        ("अप्रत्याशित_पैरामीटर", build_list_str(unexpected_roles.clone())),
        ("unexpected_roles", build_list_str(unexpected_roles)),
        ("आवश्यक_भूमिकाएँ", required_roles.clone()),
        ("required_roles", required_roles),
        ("वैकल्पिक_भूमिकाएँ", optional_roles.clone()),
        ("optional_roles", optional_roles),
    ]))
}

// ── Nyaya ────────────────────────────────────────────────────────────────────

/// Python `validate_nyaya_syllogism` — the five-member Indian syllogism.
pub fn validate_nyaya_syllogism(
    pratijna: &Value,
    hetu: &Value,
    udaharana: &Value,
    upanaya: &Value,
    nigamana: &Value,
) -> Value {
    let strip_text = |value: &Value| -> String {
        let text = value.stringify();
        if matches!(value, Value::Null) { String::new() } else { text.trim().to_string() }
    };
    let values = vec![
        ("प्रतिज्ञा", strip_text(pratijna)),
        ("हेतु", strip_text(hetu)),
        ("उदाहरण", strip_text(udaharana)),
        ("उपनय", strip_text(upanaya)),
        ("निगमन", strip_text(nigamana)),
    ];
    let missing: Vec<&str> = values
        .iter()
        .filter(|(_, value)| value.is_empty())
        .map(|(name, _)| *name)
        .collect();

    let mut warnings: Vec<String> = Vec::new();
    let (valid, message) = if !missing.is_empty() {
        (false, format!("Nyaya syllogism missing members: {}", missing.join(", ")))
    } else {
        let pratijna_text = &values[0].1;
        let nigamana_text = &values[4].1;
        let canonical = |text: &str| text.trim().to_lowercase();
        if canonical(pratijna_text) != canonical(nigamana_text) {
            (false, "Conclusion (निगमन) must match thesis (प्रतिज्ञा)".to_string())
        } else {
            let hetu_lower = canonical(&values[1].1);
            let padded = format!(" {hetu_lower} ");
            if padded.contains(" not ") || hetu_lower.starts_with("not ") || hetu_lower.starts_with("no ") {
                warnings.push("Hetu contains negation and should be reviewed carefully".to_string());
            }
            (true, "Nyaya syllogism is valid".to_string())
        }
    };

    let mut entries: Vec<(String, Value)> = vec![
        ("मान्य".to_string(), Value::Bool(valid)),
        ("valid".to_string(), Value::Bool(valid)),
        ("संदेश".to_string(), Value::Str(message.clone())),
        ("message".to_string(), Value::Str(message)),
        ("चेतावनी".to_string(), build_list_str(warnings.clone())),
        ("warnings".to_string(), build_list_str(warnings)),
    ];
    // Python spreads **values last.
    for (name, value) in values {
        entries.push((name.to_string(), Value::Str(value)));
    }
    Value::Dict(Rc::new(RefCell::new(
        entries.into_iter().map(|(key, value)| (Value::Str(key), value)).collect(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_matches_python() {
        assert_eq!(classify_padartha(&Value::Null), "अभाव");
        assert_eq!(classify_padartha(&Value::Bool(true)), "गुण");
        assert_eq!(classify_padartha(&Value::Int(5)), "द्रव्य");
        assert_eq!(classify_padartha(&Value::Str("x".into())), "द्रव्य");
    }

    #[test]
    fn nyaya_missing_member_report() {
        let report = validate_nyaya_syllogism(&Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null);
        if let Value::Dict(items) = &report {
            let is_valid = items
                .borrow()
                .iter()
                .find(|(k, _)| k.cmp_eq(&Value::Str("valid".into())))
                .map(|(_, v)| v.truthy())
                .unwrap_or(false);
            assert!(!is_valid);
        } else {
            panic!("expected dict");
        }
    }
}
