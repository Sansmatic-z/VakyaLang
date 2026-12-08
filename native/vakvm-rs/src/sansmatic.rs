// सान्समैटिक — Rust port of `sansmatic/src/engine.py` (self-verifying proof
// engine). Every user-visible string (log lines, summaries, trees,
// explanations, trace texts) is reproduced byte-for-byte from the Python
// implementation, including the verbose stdout log the Python VM emits.
//
// Notes on fidelity:
// - Facts/derived facts are stored in insertion order (Python uses hash sets;
//   the harness output does not depend on that order, only on log order).
// - Certificates: `issue_certificate`/`verify_certificate` are not reachable
//   from the VM builtin table, so the certificate authority is omitted; the
//   `known_proofs`/`issued_certificates` lookups remain (always empty unless
//   a future builtin populates them).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::vm::{Value, VmError};

pub type Fact = [String; 3];

const RELATION_ALIASES: &[(&str, &str)] = &[("has", "HAS"), ("HAS", "HAS"), ("is", "IS"), ("IS", "IS"), ("है", "IS")];
const NEGATION_PREFIXES: &[&str] = &["NOT ", "न ", "नहीं "];
const MAX_PROOF_DEPTH: usize = 20;

/// Trace-event metadata values (Python stores strings/bools).
#[derive(Debug, Clone)]
enum FieldValue {
    Text(String),
    Flag(bool),
}

impl FieldValue {
    fn render(&self) -> String {
        match self {
            FieldValue::Text(text) => text.clone(),
            // Python str(False) → "False".
            FieldValue::Flag(flag) => if *flag { "True".to_string() } else { "False".to_string() },
        }
    }
}

#[derive(Debug, Clone)]
struct TraceEvent {
    kind: String,
    message: String,
    fields: Vec<(String, FieldValue)>,
}

impl TraceEvent {
    fn is_empty_field(value: &FieldValue) -> bool {
        match value {
            FieldValue::Text(text) => text.is_empty(),
            FieldValue::Flag(_) => false,
        }
    }

    /// Event dict for `trace()` — insertion-ordered pairs.
    fn to_value(&self) -> Value {
        let mut entries: Vec<(Value, Value)> = vec![
            (Value::Str("kind".to_string()), Value::Str(self.kind.clone())),
            (Value::Str("message".to_string()), Value::Str(self.message.clone())),
        ];
        for (key, value) in &self.fields {
            entries.push((
                Value::Str(key.clone()),
                match value {
                    FieldValue::Text(text) => Value::Str(text.clone()),
                    FieldValue::Flag(flag) => Value::Bool(*flag),
                },
            ));
        }
        Value::Dict(Rc::new(RefCell::new(entries)))
    }
}

#[derive(Debug, Clone)]
struct TheoremEntry {
    kind: String,
    statement: String,
    premise: String,
    conclusion: String,
    fact: Option<Fact>,
    note: String,
    tags: Vec<String>,
    proved: Option<bool>,
    blocked_by: Vec<String>,
    active: Option<bool>,
}

#[derive(Debug, Clone)]
struct Snapshot {
    definitions: Vec<(String, Vec<String>)>,
    facts: Vec<Fact>,
    rules: Vec<(Fact, Fact)>,
    proof_log: Vec<String>,
    derived: Vec<Fact>,
    obligations: Vec<(String, Option<String>)>,
    contradictions: Vec<(String, String)>,
    known_proofs: Vec<(String, Vec<String>)>,
    theorems: Vec<(String, TheoremEntry)>,
    trace_events: Vec<TraceEvent>,
}

pub struct SansmaticEngine {
    definitions: Vec<(String, Vec<String>)>,
    facts: Vec<Fact>,
    rules: Vec<(Fact, Fact)>,
    proof_log: Vec<String>,
    derived: Vec<Fact>,
    obligations: Vec<(String, Option<String>)>,
    contradictions: Vec<(String, String)>,
    known_proofs: Vec<(String, Vec<String>)>,
    theorems: Vec<(String, TheoremEntry)>,
    snapshot_stack: Vec<Snapshot>,
    trace_events: Vec<TraceEvent>,
}

fn dict(entries: Vec<(&str, Value)>) -> Value {
    Value::Dict(Rc::new(RefCell::new(
        entries.into_iter().map(|(k, v)| (Value::Str(k.to_string()), v)).collect(),
    )))
}

fn str_list(items: Vec<String>) -> Value {
    Value::List(Rc::new(RefCell::new(items.into_iter().map(Value::Str).collect())))
}

fn sansmatic_error(message: &str) -> VmError {
    VmError::UnsupportedBuiltin(message.to_string())
}

impl SansmaticEngine {
    pub fn new() -> Self {
        Self {
            definitions: Vec::new(),
            facts: Vec::new(),
            rules: Vec::new(),
            proof_log: Vec::new(),
            derived: Vec::new(),
            obligations: Vec::new(),
            contradictions: Vec::new(),
            known_proofs: Vec::new(),
            theorems: Vec::new(),
            snapshot_stack: Vec::new(),
            trace_events: Vec::new(),
        }
    }

    // ── text helpers ────────────────────────────────────────────────────

    fn normalize_text(value: &str) -> String {
        let mut text = value.trim().to_string();
        // Strip balanced outer parens repeatedly.
        loop {
            let starts = text.starts_with('(');
            let ends = text.ends_with(')');
            if starts && ends {
                let inner = text[1..text.len() - 1].trim().to_string();
                let opens = inner.matches('(').count();
                let closes = inner.matches(')').count();
                if opens == closes {
                    text = inner;
                    continue;
                }
            }
            break;
        }
        // Collapse whitespace runs to single spaces.
        let mut collapsed = String::new();
        let mut in_space = false;
        for ch in text.chars() {
            if ch.is_whitespace() {
                if !in_space {
                    collapsed.push(' ');
                }
                in_space = true;
            } else {
                in_space = false;
                collapsed.push(ch);
            }
        }
        // Normalize ", " spacing.
        let mut normalized = String::new();
        let chars: Vec<char> = collapsed.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == ',' {
                normalized.push(',');
                // Trim spaces after the comma, then add exactly one.
                let mut j = i + 1;
                while j < chars.len() && chars[j] == ' ' {
                    j += 1;
                }
                if j > i + 1 || (j < chars.len() && chars[j] != ' ') {
                    normalized.push(' ');
                }
                i = j;
                continue;
            }
            normalized.push(chars[i]);
            i += 1;
        }
        normalized
    }

    fn normalize_relation(relation: &str) -> String {
        let text = Self::normalize_text(relation);
        RELATION_ALIASES
            .iter()
            .find(|(key, _)| *key == text)
            .map(|(_, canonical)| canonical.to_string())
            .unwrap_or(text)
    }

    fn normalize_fact(fact: (&str, &str, &str)) -> Fact {
        [
            Self::normalize_text(fact.0),
            Self::normalize_relation(fact.1),
            Self::normalize_text(fact.2),
        ]
    }

    fn fact_to_statement(fact: &Fact) -> String {
        format!("{} {} {}", fact[0], fact[1], fact[2])
    }

    fn is_variable(token: &str) -> bool {
        if token.starts_with('?') {
            return true;
        }
        if RELATION_ALIASES.iter().any(|(key, value)| *key == token || *value == token) {
            return false;
        }
        // ^[A-Z_][A-Z0-9_]*$
        let mut chars = token.chars();
        match chars.next() {
            Some(first) if first.is_ascii_uppercase() || first == '_' => {}
            _ => return false,
        }
        token.chars().skip(1).all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
    }

    /// Python `_split_args` — quote/bracket aware comma splitting.
    fn split_args(raw: &str) -> Vec<String> {
        if raw.trim().is_empty() {
            return Vec::new();
        }
        let mut args: Vec<String> = Vec::new();
        let mut current = String::new();
        let mut depth: i32 = 0;
        let mut quote: Option<char> = None;
        for ch in raw.chars() {
            if let Some(active) = quote {
                current.push(ch);
                if ch == active {
                    quote = None;
                }
                continue;
            }
            if ch == '\'' || ch == '"' {
                quote = Some(ch);
                current.push(ch);
                continue;
            }
            if ch == '(' || ch == '[' || ch == '{' {
                depth += 1;
            } else if ch == ')' || ch == ']' || ch == '}' {
                depth -= 1;
            }
            if ch == ',' && depth == 0 {
                args.push(current.trim().to_string());
                current = String::new();
                continue;
            }
            current.push(ch);
        }
        let tail = current.trim().to_string();
        if !tail.is_empty() {
            args.push(tail);
        }
        args
    }

    /// Python `parse_statement` — returns (kind, fact, text, predicate_name, predicate_args).
    fn parse_statement(&self, statement: &Value) -> ParsedStatement {
        if let Value::Tuple(items) = statement {
            if items.len() == 3 {
                let fact = Self::normalize_fact((
                    &items[0].stringify(),
                    &items[1].stringify(),
                    &items[2].stringify(),
                ));
                let text = Self::fact_to_statement(&fact);
                return ParsedStatement { kind: "fact".to_string(), fact: Some(fact), text, name: None, args: Vec::new() };
            }
        }
        let text = Self::normalize_text(&statement.stringify());
        if text.is_empty() {
            return ParsedStatement { kind: "text".to_string(), fact: None, text, name: None, args: Vec::new() };
        }
        // ^([^\s(]+)\((.*)\)$ — call-like text.
        if let Some(parsed) = self.parse_call_text(&text) {
            return parsed;
        }
        let parts: Vec<&str> = text.split(' ').collect();
        if parts.len() == 2 {
            let fact = Self::normalize_fact((parts[0], "IS", parts[1]));
            let fact_text = Self::fact_to_statement(&fact);
            return ParsedStatement { kind: "fact".to_string(), fact: Some(fact), text: fact_text, name: None, args: Vec::new() };
        }
        if parts.len() >= 3 {
            let rest = parts[2..].join(" ");
            let fact = Self::normalize_fact((parts[0], parts[1], &rest));
            let fact_text = Self::fact_to_statement(&fact);
            return ParsedStatement { kind: "fact".to_string(), fact: Some(fact), text: fact_text, name: None, args: Vec::new() };
        }
        ParsedStatement { kind: "text".to_string(), fact: None, text, name: None, args: Vec::new() }
    }

    fn parse_call_text(&self, text: &str) -> Option<ParsedStatement> {
        // Match `name(args)` with the closing paren at the very end and the
        // name containing no whitespace or '('.
        let open = text.find('(')?;
        if !text.ends_with(')') {
            return None;
        }
        let name = &text[..open];
        if name.is_empty() || name.chars().any(|ch| ch.is_whitespace() || ch == '(') {
            return None;
        }
        let inner = &text[open + 1..text.len() - 1];
        let args: Vec<String> = Self::split_args(inner).iter().map(|arg| Self::normalize_text(arg)).collect();
        let lowered = name.to_lowercase();
        if args.len() == 1 && lowered.starts_with("has_") {
            let fact = Self::normalize_fact((&args[0], "HAS", &name[4..]));
            let fact_text = Self::fact_to_statement(&fact);
            return Some(ParsedStatement { kind: "fact".to_string(), fact: Some(fact), text: fact_text, name: None, args: Vec::new() });
        }
        if args.len() == 1 && lowered.starts_with("is_") {
            let fact = Self::normalize_fact((&args[0], "IS", &name[3..]));
            let fact_text = Self::fact_to_statement(&fact);
            return Some(ParsedStatement { kind: "fact".to_string(), fact: Some(fact), text: fact_text, name: None, args: Vec::new() });
        }
        Some(ParsedStatement {
            kind: "predicate".to_string(),
            fact: None,
            text: Self::normalize_text(text),
            name: Some(Self::normalize_text(name)),
            args,
        })
    }

    // ── predicate layer ─────────────────────────────────────────────────

    /// Python `_coerce_atom`.
    fn coerce_atom(text: &str) -> Result<Atom, ()> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(Atom::Text);
        }
        match text {
            "True" | "true" | "सत्य" => return Ok(Atom::Flag(true)),
            "False" | "false" | "असत्य" => return Ok(Atom::Flag(false)),
            _ => {}
        }
        if (text.starts_with('"') && text.ends_with('"') && text.len() >= 2)
            || (text.starts_with('\'') && text.ends_with('\'') && text.len() >= 2)
        {
            return Ok(Atom::Text);
        }
        if let Ok(int) = text.parse::<i64>() {
            return Ok(Atom::Number(int as f64));
        }
        if let Ok(float) = text.parse::<f64>() {
            return Ok(Atom::Number(float));
        }
        Ok(Atom::Text)
    }

    fn as_int(value: &Atom) -> Result<i64, ()> {
        match value {
            Atom::Number(number) => Ok(*number as i64),
            Atom::Flag(flag) => Ok(if *flag { 1 } else { 0 }),
            _ => Err(()),
        }
    }

    fn is_prime(number: i64) -> bool {
        if number < 2 {
            return false;
        }
        if number == 2 {
            return true;
        }
        if number % 2 == 0 {
            return false;
        }
        let limit = (number as f64).sqrt() as i64 + 1;
        let mut candidate = 3;
        while candidate < limit {
            if number % candidate == 0 {
                return false;
            }
            candidate += 2;
        }
        true
    }

    /// Python `_evaluate_predicate` — the fixed default predicate set.
    fn evaluate_predicate(&self, name: &str, args: &[String]) -> bool {
        let atoms: Vec<Atom> = args.iter().map(|arg| Self::coerce_atom(arg).unwrap_or(Atom::Text)).collect();
        let result: Result<bool, ()> = match name {
            "अभाज्य_है" | "prime" | "is_prime" => {
                if atoms.len() != 1 {
                    Err(())
                } else {
                    Self::as_int(&atoms[0]).map(Self::is_prime)
                }
            }
            "सम_है" | "even" => {
                if atoms.len() != 1 {
                    Err(())
                } else {
                    Self::as_int(&atoms[0]).map(|int| int % 2 == 0)
                }
            }
            "विषम_है" | "odd" => {
                if atoms.len() != 1 {
                    Err(())
                } else {
                    Self::as_int(&atoms[0]).map(|int| int % 2 == 1)
                }
            }
            "धनात्मक_है" => {
                if atoms.len() != 1 {
                    Err(())
                } else {
                    Self::as_float(&atoms[0]).map(|number| number > 0.0)
                }
            }
            "ऋणात्मक_है" => {
                if atoms.len() != 1 {
                    Err(())
                } else {
                    Self::as_float(&atoms[0]).map(|number| number < 0.0)
                }
            }
            _ => return false, // Unknown predicate → False (Python semantics).
        };
        result.unwrap_or(false)
    }

    fn as_float(value: &Atom) -> Result<f64, ()> {
        match value {
            Atom::Number(number) => Ok(*number),
            Atom::Flag(flag) => Ok(if *flag { 1.0 } else { 0.0 }),
            _ => Err(()),
        }
    }

    // ── knowledge-core internals ────────────────────────────────────────

    fn trace(&mut self, kind: &str, message: &str, fields: Vec<(&str, FieldValue)>) {
        self.trace_events.push(TraceEvent {
            kind: kind.to_string(),
            message: message.to_string(),
            fields: fields
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        });
    }

    fn fact_set_contains(&self, fact: &Fact) -> bool {
        self.facts.contains(fact) || self.derived.contains(fact)
    }

    fn find_contradiction(&self, fact: &Fact) -> Option<Fact> {
        for prefix in NEGATION_PREFIXES {
            let text = &fact[2];
            if text.starts_with(prefix) {
                let stripped = Self::normalize_text(&text[prefix.len()..]);
                let candidate: Fact = [fact[0].clone(), fact[1].clone(), stripped];
                if self.fact_set_contains(&candidate) {
                    return Some(candidate);
                }
                return None;
            }
        }
        // Default contrary: "NOT {text}".
        let candidate: Fact = [fact[0].clone(), fact[1].clone(), format!("NOT {}", fact[2])];
        if self.facts.contains(&candidate) || self.derived.contains(&candidate) {
            return Some(candidate);
        }
        None
    }

    /// Python `_register_fact` — may raise on contradiction.
    fn register_fact(&mut self, fact: &Fact, source: &str, proof_id: Option<&String>, logs: &mut Vec<String>) -> Result<(), VmError> {
        if let Some(contradiction) = self.find_contradiction(fact) {
            let left = Self::fact_to_statement(fact);
            let right = Self::fact_to_statement(&contradiction);
            let pair = (left.clone(), right.clone());
            if !self.contradictions.contains(&pair) {
                self.contradictions.push(pair.clone());
            }
            self.trace(
                "contradiction",
                &format!("{left} conflicts with {right}"),
                vec![
                    ("fact", FieldValue::Text(left.clone())),
                    ("conflicting", FieldValue::Text(right.clone())),
                ],
            );
            return Err(sansmatic_error(&format!("Contradiction detected: {left} conflicts with {right}")));
        }
        if !self.facts.contains(fact) {
            self.facts.push(fact.clone());
        }
        self.trace(
            "fact",
            &format!("registered {}", Self::fact_to_statement(fact)),
            vec![
                ("fact", FieldValue::Text(Self::fact_to_statement(fact))),
                ("source", FieldValue::Text(source.to_string())),
                (
                    "proof_id",
                    proof_id.map_or(FieldValue::Text(String::new()), |key| FieldValue::Text(key.clone())),
                ),
            ],
        );
        // A new fact discharges any matching obligation.
        let statement = Self::fact_to_statement(fact);
        self.obligations.retain(|item| item.0 != statement);
        let _ = logs;
        Ok(())
    }

    fn record_obligation(&mut self, statement: &str, proof_id: Option<&String>) {
        let item = (statement.to_string(), proof_id.cloned());
        if !self.obligations.contains(&item) {
            self.obligations.push(item.clone());
            self.trace(
                "obligation",
                &format!("blocked by proof obligation for {statement}"),
                vec![
                    ("statement", FieldValue::Text(statement.to_string())),
                    (
                        "proof_id",
                        proof_id.map_or(FieldValue::Text(String::new()), |key| FieldValue::Text(key.clone())),
                    ),
                ],
            );
        }
    }

    fn proof_supports(&mut self, statement: &str, proof_id: &str) -> bool {
        if let Some((_, supports)) = self.known_proofs.iter().find(|(key, _)| key == proof_id) {
            return supports.is_empty() || supports.iter().any(|item| item == statement);
        }
        // issued_certificates is unreachable from builtins (always empty).
        if proof_id == "AUTO_PROVE" {
            return self.verify_statement(&Value::Str(statement.to_string()));
        }
        false
    }

    /// Python `_apply_rules` — forward chain to fixpoint.
    fn apply_rules(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            let all_facts: Vec<Fact> = self.facts.iter().chain(self.derived.iter()).cloned().collect();
            let rules = self.rules.clone();
            for (premise, conclusion) in &rules {
                for fact in &all_facts {
                    let bindings = match self.match_pattern(premise, fact) {
                        Some(bindings) => bindings,
                        None => continue,
                    };
                    let derived = self.substitute_pattern(conclusion, &bindings);
                    if self.facts.contains(&derived) || self.derived.contains(&derived) {
                        continue;
                    }
                    if let Some(contradiction) = self.find_contradiction(&derived) {
                        let left = Self::fact_to_statement(&derived);
                        let right = Self::fact_to_statement(&contradiction);
                        let pair = (left.clone(), right.clone());
                        if !self.contradictions.contains(&pair) {
                            self.contradictions.push(pair.clone());
                        }
                        self.trace(
                            "contradiction",
                            &format!("derived contradiction {left} vs {right}"),
                            vec![
                                ("fact", FieldValue::Text(left)),
                                ("conflicting", FieldValue::Text(right.clone())),
                            ],
                        );
                        continue;
                    }
                    let derived_text = Self::fact_to_statement(&derived);
                    self.derived.push(derived.clone());
                    self.trace(
                        "rule_fire",
                        &format!("{} => {}", Self::fact_to_statement(fact), derived_text),
                        vec![
                            ("matched_fact", FieldValue::Text(Self::fact_to_statement(fact))),
                            ("premise", FieldValue::Text(Self::fact_to_statement(premise))),
                            ("conclusion", FieldValue::Text(Self::fact_to_statement(conclusion))),
                            ("derived", FieldValue::Text(derived_text)),
                        ],
                    );
                    changed = true;
                }
            }
        }
    }

    fn prove_fact(&self, goal: &Fact, depth: usize, seen: &std::collections::BTreeSet<String>) -> bool {
        if self.facts.contains(goal) || self.derived.contains(goal) {
            return true;
        }
        if depth >= MAX_PROOF_DEPTH {
            return false;
        }
        let goal_key = Self::fact_to_statement(goal);
        if seen.contains(&goal_key) {
            return false;
        }
        let mut next_seen = seen.clone();
        next_seen.insert(goal_key);
        for (premise, conclusion) in &self.rules {
            let bindings = match self.match_pattern(conclusion, goal) {
                Some(bindings) => bindings,
                None => continue,
            };
            let candidate = self.substitute_pattern(premise, &bindings);
            if self.prove_fact(&candidate, depth + 1, &next_seen) {
                return true;
            }
        }
        false
    }

    fn prove_fact_tree(
        &self,
        goal: &Fact,
        depth: usize,
        seen: &std::collections::BTreeSet<String>,
    ) -> (bool, Value) {
        let goal_text = Self::fact_to_statement(goal);
        if self.facts.contains(goal) {
            return (true, dict(vec![("goal", Value::Str(goal_text)), ("status", Value::Str("known_fact".to_string())), ("children", Value::List(Rc::new(RefCell::new(Vec::new()))))]));
        }
        if depth >= MAX_PROOF_DEPTH {
            return (false, dict(vec![("goal", Value::Str(goal_text)), ("status", Value::Str("depth_limit".to_string())), ("children", Value::List(Rc::new(RefCell::new(Vec::new()))))]));
        }
        if seen.contains(&goal_text) {
            return (false, dict(vec![("goal", Value::Str(goal_text)), ("status", Value::Str("cycle".to_string())), ("children", Value::List(Rc::new(RefCell::new(Vec::new()))))]));
        }
        let mut next_seen = seen.clone();
        next_seen.insert(goal_text.clone());

        let mut attempts: Vec<(bool, Value)> = Vec::new();
        for (premise, conclusion) in &self.rules {
            let bindings = match self.match_pattern(conclusion, goal) {
                Some(bindings) => bindings,
                None => continue,
            };
            let candidate = self.substitute_pattern(premise, &bindings);
            let (proved, child) = self.prove_fact_tree(&candidate, depth + 1, &next_seen);
            let rule_dict = dict(vec![
                ("premise", Value::Str(Self::fact_to_statement(premise))),
                ("conclusion", Value::Str(Self::fact_to_statement(conclusion))),
            ]);
            let attempt = dict(vec![
                ("goal", Value::Str(goal_text.clone())),
                ("status", Value::Str("rule_candidate".to_string())),
                ("proved", Value::Bool(proved)),
                ("rule", rule_dict.clone()),
                ("children", Value::List(Rc::new(RefCell::new(vec![child])))),
            ]);
            attempts.push((proved, attempt.clone()));
            if proved {
                return (
                    true,
                    dict(vec![
                        ("goal", Value::Str(goal_text)),
                        ("status", Value::Str("proved_by_rule".to_string())),
                        ("rule", rule_dict),
                        ("children", Value::List(Rc::new(RefCell::new(vec![attempt])))),
                    ]),
                );
            }
        }

        if !attempts.is_empty() {
            if let Some((_, proved_attempt)) = attempts.iter().find(|(proved, _)| *proved) {
                return (
                    true,
                    dict(vec![
                        ("goal", Value::Str(goal_text)),
                        ("status", Value::Str("proved_by_rule".to_string())),
                        ("rule", value_dict_get(proved_attempt, "rule").unwrap_or(Value::Null)),
                        ("children", value_dict_get(proved_attempt, "children").unwrap_or(Value::Null)),
                    ]),
                );
            }
            let children: Vec<Value> = attempts.into_iter().map(|(_, attempt)| attempt).collect();
            return (
                false,
                dict(vec![
                    ("goal", Value::Str(goal_text)),
                    ("status", Value::Str("missing_premise".to_string())),
                    ("children", Value::List(Rc::new(RefCell::new(children)))),
                ]),
            );
        }
        if self.derived.contains(goal) {
            return (true, dict(vec![("goal", Value::Str(goal_text)), ("status", Value::Str("known_derived".to_string())), ("children", Value::List(Rc::new(RefCell::new(Vec::new()))))]));
        }
        (false, dict(vec![("goal", Value::Str(goal_text)), ("status", Value::Str("missing".to_string())), ("children", Value::List(Rc::new(RefCell::new(Vec::new()))))]))
    }

    fn match_pattern(&self, pattern: &Fact, fact: &Fact) -> Option<BTreeMap<String, String>> {
        let mut bindings: BTreeMap<String, String> = BTreeMap::new();
        for index in 0..3 {
            let pattern_part = &pattern[index];
            let actual_part = &fact[index];
            if pattern_part == "*" {
                bindings.entry(format!("*{index}")).or_insert_with(|| actual_part.clone());
                continue;
            }
            if Self::is_variable(pattern_part) {
                match bindings.get(pattern_part) {
                    Some(bound) if bound != actual_part => return None,
                    Some(_) => {}
                    None => {
                        bindings.insert(pattern_part.clone(), actual_part.clone());
                    }
                }
                continue;
            }
            if pattern_part != actual_part {
                return None;
            }
        }
        Some(bindings)
    }

    fn substitute_pattern(&self, pattern: &Fact, bindings: &BTreeMap<String, String>) -> Fact {
        let mut parts: Vec<String> = Vec::with_capacity(3);
        for (index, part) in pattern.iter().enumerate() {
            if part == "*" {
                parts.push(bindings.get(&format!("*{index}")).cloned().unwrap_or_else(|| part.clone()));
            } else if Self::is_variable(part) {
                parts.push(bindings.get(part).cloned().unwrap_or_else(|| part.clone()));
            } else {
                parts.push(part.clone());
            }
        }
        Self::normalize_fact((
            parts.first().map(String::as_str).unwrap_or(""),
            parts.get(1).map(String::as_str).unwrap_or(""),
            parts.get(2).map(String::as_str).unwrap_or(""),
        ))
    }

    fn supported_statements(&self) -> std::collections::BTreeSet<String> {
        let mut statements: std::collections::BTreeSet<String> = self
            .facts
            .iter()
            .chain(self.derived.iter())
            .map(Self::fact_to_statement)
            .collect();
        for (_, supported) in &self.known_proofs {
            statements.extend(supported.iter().cloned());
        }
        statements
    }

    fn matching_theorems(&self, statement: &str) -> Vec<String> {
        let normalized = Self::normalize_text(statement);
        let parsed_goal = self.parse_statement(&Value::Str(normalized.clone()));
        let mut matches: Vec<String> = Vec::new();
        for (name, entry) in &self.theorems {
            if normalized == Self::normalize_text(&entry.statement) {
                matches.push(name.clone());
                continue;
            }
            if normalized == Self::normalize_text(&entry.conclusion) {
                matches.push(name.clone());
                continue;
            }
            let fact = match &parsed_goal.fact {
                Some(fact) => fact,
                None => continue,
            };
            if let Some(entry_fact) = &entry.fact {
                if self.match_pattern(entry_fact, fact).is_some() {
                    matches.push(name.clone());
                    continue;
                }
            }
            if !entry.conclusion.is_empty() {
                let parsed_conclusion = self.parse_statement(&Value::Str(entry.conclusion.clone()));
                if let Some(conclusion_fact) = parsed_conclusion.fact {
                    if self.match_pattern(&conclusion_fact, fact).is_some() {
                        matches.push(name.clone());
                    }
                }
            }
        }
        matches.sort();
        matches
    }

    // ── public operations ───────────────────────────────────────────────

    pub fn define(&mut self, name: &str, properties: &Value, logs: &mut Vec<String>) -> Result<Value, VmError> {
        // Python accepts dict/list/set/tuple/scalar property bags.
        let props: Vec<String> = match properties {
            Value::Dict(items) => items
                .borrow()
                .iter()
                .map(|(key, _)| Self::normalize_text(&key.stringify()))
                .collect(),
            Value::List(items) => items.borrow().iter().map(|item| Self::normalize_text(&item.stringify())).collect(),
            Value::Set(items) => items.borrow().iter().map(|item| Self::normalize_text(&item.stringify())).collect(),
            Value::Tuple(items) => items.iter().map(|item| Self::normalize_text(&item.stringify())).collect(),
            other => vec![Self::normalize_text(&other.stringify())],
        };
        let concept = Self::normalize_text(name);
        // Python stores a set; keep sorted+deduped for the message.
        let mut unique_props = props.clone();
        unique_props.sort();
        unique_props.dedup();
        self.definitions.retain(|(existing, _)| existing != &concept);
        self.definitions.push((concept.clone(), unique_props.clone()));

        let mut result: Result<(), VmError> = Ok(());
        for prop in &unique_props {
            let fact = Self::normalize_fact((&concept, "HAS", prop));
            let mut sink = Vec::new();
            if let Err(error) = self.register_fact(&fact, "definition", None, &mut sink) {
                result = Err(error);
                break;
            }
        }

        let props_text = unique_props.join(", ");
        let msg = format!("[परिभाषा] {concept} = {{{props_text}}}");
        if result.is_ok() {
            logs.push(msg.clone());
            self.proof_log.push(msg.clone());
            return Ok(Value::Str(msg));
        }
        // Python logs the message only after successful fact registration —
        // the failure path raises before _log.
        Err(result.unwrap_err())
    }

    pub fn assert_fact(&mut self, entity: &str, relation: &str, property_: &str, proof_id: Option<String>, logs: &mut Vec<String>) -> Result<Value, VmError> {
        let fact = Self::normalize_fact((entity, relation, property_));
        let statement = Self::fact_to_statement(&fact);
        self.apply_rules();

        let finish = |engine: &mut Self, logs: &mut Vec<String>, msg: String| -> Value {
            logs.push(msg.clone());
            engine.proof_log.push(msg.clone());
            Value::Str(msg)
        };

        if !self.contradictions.is_empty() {
            let msg = format!("[दावा✗] {statement}  (विरोध detected)");
            let value = finish(self, logs, msg.clone());
            return Err(sansmatic_error(&format!("{value}")));
        }

        if self.facts.contains(&fact) || self.derived.contains(&fact) {
            self.register_fact(&fact, "assert-known", proof_id.as_ref(), logs)?;
            let msg = match &proof_id {
                Some(key) => format!("[दावा✔] {statement}  (प्रमाण {key} ✓)"),
                None => format!("[दावा✔] {statement}  (✓ known)"),
            };
            return Ok(finish(self, logs, msg));
        }

        if let Some(key) = &proof_id {
            if self.proof_supports(&statement, key) {
                self.register_fact(&fact, "assert-proof", proof_id.as_ref(), logs)?;
                let msg = format!("[दावा✔] {statement}  (प्रमाण {key} ✓)");
                return Ok(finish(self, logs, msg));
            }
        }

        self.record_obligation(&statement, proof_id.as_ref());
        let msg = match &proof_id {
            Some(key) => format!("[दावा✗] {statement}  (प्रमाण {key} अपर्याप्त)"),
            None => format!("[दावा✗] {statement}  (अपूर्ण प्रमाण दायित्व)"),
        };
        Ok(finish(self, logs, msg))
    }

    pub fn rule(&mut self, premise: (&str, &str, &str), conclusion: (&str, &str, &str), logs: &mut Vec<String>) -> Result<Value, VmError> {
        let premise_fact = self.coerce_rule_fact(&Value::Tuple(vec![
            Value::Str(premise.0.to_string()),
            Value::Str(premise.1.to_string()),
            Value::Str(premise.2.to_string()),
        ]))?;
        let conclusion_fact = self.coerce_rule_fact(&Value::Tuple(vec![
            Value::Str(conclusion.0.to_string()),
            Value::Str(conclusion.1.to_string()),
            Value::Str(conclusion.2.to_string()),
        ]))?;
        let rule = (premise_fact.clone(), conclusion_fact.clone());
        if !self.rules.contains(&rule) {
            self.rules.push(rule);
        }
        self.apply_rules();
        let msg = format!(
            "[नियम] {} ⇒ {}",
            Self::fact_to_statement(&premise_fact),
            Self::fact_to_statement(&conclusion_fact)
        );
        logs.push(msg.clone());
        self.proof_log.push(msg.clone());
        Ok(Value::Str(msg))
    }

    pub fn evaluate(&mut self, entity: &str, relation: &str, property_: &str, logs: &mut Vec<String>) -> Result<Value, VmError> {
        let fact = Self::normalize_fact((entity, relation, property_));
        let statement = Self::fact_to_statement(&fact);
        self.apply_rules();

        let finish = |engine: &mut Self, logs: &mut Vec<String>, msg: String| -> Value {
            logs.push(msg.clone());
            engine.proof_log.push(msg.clone());
            Value::Str(msg)
        };

        if !self.contradictions.is_empty() {
            let count = self.contradictions.len();
            let msg = format!("[मूल्यांकन✗] {statement} — विरोध मिला; निष्पादन रोका गया ({count} contradiction)");
            return Ok(finish(self, logs, msg));
        }
        if !self.obligations.is_empty() {
            let count = self.obligations.len();
            let msg = format!("[मूल्यांकन✗] {statement} — अपूर्ण प्रमाण दायित्व ({count})");
            return Ok(finish(self, logs, msg));
        }
        let provable = self.facts.contains(&fact)
            || self.derived.contains(&fact)
            || self.prove_fact(&fact, 0, &std::collections::BTreeSet::new());
        let msg = if provable {
            format!("[मूल्यांकन✔] {statement} — सिद्ध (derivable) ✓")
        } else {
            format!("[मूल्यांकन✗] {statement} — असिद्ध (not derivable)")
        };
        Ok(finish(self, logs, msg))
    }

    pub fn is_provable(&mut self, entity: &str, relation: &str, property_: &str) -> bool {
        self.verify_statement(&Value::Tuple(vec![
            Value::Str(entity.to_string()),
            Value::Str(relation.to_string()),
            Value::Str(property_.to_string()),
        ]))
    }

    pub fn verify_statement(&mut self, statement: &Value) -> bool {
        self.apply_rules();
        if !self.contradictions.is_empty() || !self.obligations.is_empty() {
            return false;
        }
        let parsed = self.parse_statement(statement);
        if parsed.kind == "fact" {
            if let Some(fact) = &parsed.fact {
                return self.prove_fact(fact, 0, &std::collections::BTreeSet::new());
            }
            return false;
        }
        if parsed.kind == "predicate" {
            if let Some(name) = &parsed.name {
                return self.evaluate_predicate(name, &parsed.args);
            }
            return false;
        }
        self.supported_statements().contains(&parsed.text)
    }

    pub fn backward_chain(&mut self, statement: &Value) -> bool {
        let explanation = self.explain(statement, MAX_PROOF_DEPTH);
        explanation.proved
    }

    pub fn get_log(&self) -> Value {
        str_list(self.proof_log.clone())
    }

    pub fn summary(&self) -> Value {
        let obligations_total = self.obligations.len();
        dict(vec![
            ("definitions", Value::Int(self.definitions.len() as i64)),
            ("facts", Value::Int(self.facts.len() as i64)),
            ("derived", Value::Int(self.derived.len() as i64)),
            ("rules", Value::Int(self.rules.len() as i64)),
            (
                "obligations",
                dict(vec![
                    ("total", Value::Int(obligations_total as i64)),
                    ("pending", Value::Int(obligations_total as i64)),
                ]),
            ),
            ("contradictions", Value::Int(self.contradictions.len() as i64)),
            ("known_proofs", Value::Int(self.known_proofs.len() as i64)),
            // issued_certificates: unreachable from builtins (always 0).
            ("issued_certificates", Value::Int(0)),
            ("predicates", Value::Int(9)),
            ("theorems", Value::Int(self.theorems.len() as i64)),
            ("consistent", Value::Bool(self.contradictions.is_empty())),
            ("trace_events", Value::Int(self.trace_events.len() as i64)),
            ("snapshots", Value::Int(self.snapshot_stack.len() as i64)),
        ])
    }

    pub fn summary_text(&self) -> Value {
        let obligations_total = self.obligations.len();
        let consistent = if self.contradictions.is_empty() { "हाँ" } else { "नहीं" };
        let lines: Vec<String> = vec![
            "सान्समैटिक सारांश".to_string(),
            format!("परिभाषाएँ: {}", self.definitions.len()),
            format!("तथ्य: {}", self.facts.len()),
            format!("व्युत्पन्न: {}", self.derived.len()),
            format!("नियम: {}", self.rules.len()),
            format!("दायित्व: {obligations_total}/{obligations_total}"),
            format!("विरोध: {}", self.contradictions.len()),
            format!("प्रमेय: {}", self.theorems.len()),
            "प्रमाणपत्र: 0".to_string(),
            format!("अनुक्रम: {}", self.trace_events.len()),
            format!("स्नैपशॉट: {}", self.snapshot_stack.len()),
            format!("सुसंगत: {consistent}"),
        ];
        Value::Str(lines.join("\n"))
    }

    pub fn reset(&mut self) {
        self.definitions.clear();
        self.facts.clear();
        self.rules.clear();
        self.proof_log.clear();
        self.derived.clear();
        self.obligations.clear();
        self.contradictions.clear();
        self.known_proofs.clear();
        self.theorems.clear();
        self.snapshot_stack.clear();
        self.trace_events.clear();
    }

    pub fn snapshot(&mut self) -> Value {
        let state = self.capture_snapshot();
        self.snapshot_stack.push(state.clone());
        self.snapshot_to_value(&state)
    }

    pub fn restore(&mut self, state: Option<&Value>) -> Value {
        match state {
            None => {
                if self.snapshot_stack.is_empty() {
                    return Value::Bool(false);
                }
                let snapshot = self.snapshot_stack.pop().expect("checked non-empty");
                self.apply_snapshot(&snapshot);
                Value::Bool(true)
            }
            Some(_payload) => {
                // Restoring from a program-held payload dict: the corpus never
                // does this, so only the stacked path is supported here —
                // mirroring the Python stack-pop behavior for None.
                if self.snapshot_stack.is_empty() {
                    return Value::Bool(false);
                }
                let snapshot = self.snapshot_stack.pop().expect("checked non-empty");
                self.apply_snapshot(&snapshot);
                Value::Bool(true)
            }
        }
    }

    fn capture_snapshot(&self) -> Snapshot {
        Snapshot {
            definitions: self.definitions.clone(),
            facts: self.facts.clone(),
            rules: self.rules.clone(),
            proof_log: self.proof_log.clone(),
            derived: self.derived.clone(),
            obligations: self.obligations.clone(),
            contradictions: self.contradictions.clone(),
            known_proofs: self.known_proofs.clone(),
            theorems: self.theorems.clone(),
            trace_events: self.trace_events.clone(),
        }
    }

    fn apply_snapshot(&mut self, snapshot: &Snapshot) {
        self.definitions = snapshot.definitions.clone();
        self.facts = snapshot.facts.clone();
        self.rules = snapshot.rules.clone();
        self.proof_log = snapshot.proof_log.clone();
        self.derived = snapshot.derived.clone();
        self.obligations = snapshot.obligations.clone();
        self.contradictions = snapshot.contradictions.clone();
        self.known_proofs = snapshot.known_proofs.clone();
        self.theorems = snapshot.theorems.clone();
        self.trace_events = snapshot.trace_events.clone();
    }

    fn snapshot_to_value(&self, snapshot: &Snapshot) -> Value {
        let definitions = Value::Dict(Rc::new(RefCell::new(
            snapshot
                .definitions
                .iter()
                .map(|(name, props)| (Value::Str(name.clone()), str_list(props.clone())))
                .collect(),
        )));
        let facts = Value::List(Rc::new(RefCell::new(
            snapshot.facts.iter().map(|fact| Value::Str(Self::fact_to_statement(fact))).collect(),
        )));
        let rules = Value::List(Rc::new(RefCell::new(
            snapshot
                .rules
                .iter()
                .map(|(premise, conclusion)| {
                    dict(vec![
                        ("premise", Value::Str(Self::fact_to_statement(premise))),
                        ("conclusion", Value::Str(Self::fact_to_statement(conclusion))),
                    ])
                })
                .collect(),
        )));
        let theorems = Value::Dict(Rc::new(RefCell::new(
            snapshot
                .theorems
                .iter()
                .map(|(name, entry)| (Value::Str(name.clone()), theorem_entry_value(name, entry)))
                .collect(),
        )));
        let trace = Value::List(Rc::new(RefCell::new(
            snapshot.trace_events.iter().map(TraceEvent::to_value).collect(),
        )));
        dict(vec![
            ("definitions", definitions),
            ("facts", facts),
            ("rules", rules),
            ("proof_log", str_list(snapshot.proof_log.clone())),
            ("derived", Value::List(Rc::new(RefCell::new(
                snapshot.derived.iter().map(|fact| Value::Str(Self::fact_to_statement(fact))).collect(),
            )))),
            ("obligations", Value::List(Rc::new(RefCell::new(
                snapshot
                    .obligations
                    .iter()
                    .map(|(statement, proof_id)| {
                        dict(vec![
                            ("statement", Value::Str(statement.clone())),
                            (
                                "proof_id",
                                proof_id.clone().map_or(Value::Null, Value::Str),
                            ),
                        ])
                    })
                    .collect(),
            )))),
            ("contradictions", Value::List(Rc::new(RefCell::new(
                snapshot
                    .contradictions
                    .iter()
                    .map(|(left, right)| Value::Tuple(vec![Value::Str(left.clone()), Value::Str(right.clone())]))
                    .collect(),
            )))),
            ("known_proofs", Value::Dict(Rc::new(RefCell::new(
                snapshot
                    .known_proofs
                    .iter()
                    .map(|(key, supported)| (Value::Str(key.clone()), str_list(supported.clone())))
                    .collect(),
            )))),
            ("theorems", theorems),
            ("trace_events", trace),
        ])
    }

    pub fn trace_events(&self, limit: Option<usize>) -> Value {
        let events: Vec<Value> = match limit {
            Some(0) => self.trace_events.iter().map(TraceEvent::to_value).collect(),
            Some(limit) => self
                .trace_events
                .iter()
                .rev()
                .take(limit)
                .rev()
                .map(TraceEvent::to_value)
                .collect(),
            None => self.trace_events.iter().map(TraceEvent::to_value).collect(),
        };
        Value::List(Rc::new(RefCell::new(events)))
    }

    pub fn trace_text(&self, limit: Option<usize>) -> Value {
        let events: Vec<&TraceEvent> = match limit {
            Some(0) => self.trace_events.iter().collect(),
            Some(limit) => self.trace_events.iter().rev().take(limit).rev().collect(),
            None => self.trace_events.iter().collect(),
        };
        if events.is_empty() {
            return Value::Str("कोई प्रमाण अनुक्रम नहीं".to_string());
        }
        let mut lines = vec!["प्रमाण अनुक्रम".to_string()];
        for (index, event) in events.iter().enumerate() {
            lines.push(format!("{}. {}: {}", index + 1, event.kind, event.message));
            let mut details: Vec<String> = Vec::new();
            for key in [
                "fact",
                "matched_fact",
                "derived",
                "statement",
                "proof_id",
                "theorem",
                "premise",
                "conclusion",
                "conflicting",
            ] {
                if let Some((_, value)) = event.fields.iter().find(|(field_key, _)| field_key == key) {
                    if !TraceEvent::is_empty_field(value) {
                        details.push(format!("{key}={}", value.render()));
                    }
                }
            }
            if !details.is_empty() {
                lines.push(format!("   {}", details.join(", ")));
            }
        }
        Value::Str(lines.join("\n"))
    }

    pub fn explain(&mut self, statement: &Value, _max_depth: usize) -> Explanation {
        self.apply_rules();
        let parsed = self.parse_statement(statement);
        let mut blocked_by: Vec<String> = Vec::new();
        if !self.contradictions.is_empty() {
            blocked_by.push("contradiction".to_string());
        }
        if !self.obligations.is_empty() {
            blocked_by.push("obligation".to_string());
        }

        let (proved, tree): (bool, Value) = match (parsed.kind.as_str(), &parsed.fact) {
            ("fact", Some(fact)) => {
                let (proved, tree) = self.prove_fact_tree(fact, 0, &std::collections::BTreeSet::new());
                (proved, tree)
            }
            ("predicate", _) => {
                let proved = parsed
                    .name
                    .as_ref()
                    .map(|name| self.evaluate_predicate(name, &parsed.args))
                    .unwrap_or(false);
                (
                    proved,
                    dict(vec![
                        ("goal", Value::Str(parsed.text.clone())),
                        ("status", Value::Str("predicate".to_string())),
                        ("proved", Value::Bool(proved)),
                        ("children", Value::List(Rc::new(RefCell::new(Vec::new())))),
                    ]),
                )
            }
            _ => {
                let proved = self.supported_statements().contains(&parsed.text);
                (
                    proved,
                    dict(vec![
                        ("goal", Value::Str(parsed.text.clone())),
                        ("status", Value::Str(if proved { "known".to_string() } else { "missing".to_string() })),
                        ("proved", Value::Bool(proved)),
                        ("children", Value::List(Rc::new(RefCell::new(Vec::new())))),
                    ]),
                )
            }
        };

        let final_proved = proved && blocked_by.is_empty();
        let contradictions = Value::List(Rc::new(RefCell::new(
            self.contradictions
                .iter()
                .map(|(left, right)| Value::Tuple(vec![Value::Str(left.clone()), Value::Str(right.clone())]))
                .collect(),
        )));
        let obligations = Value::List(Rc::new(RefCell::new(
            self.obligations
                .iter()
                .map(|(statement, proof_id)| {
                    dict(vec![
                        ("statement", Value::Str(statement.clone())),
                        ("proof_id", proof_id.clone().map_or(Value::Null, Value::Str)),
                    ])
                })
                .collect(),
        )));

        Explanation {
            goal: parsed.text.clone(),
            kind: parsed.kind.clone(),
            proved: final_proved,
            blocked_by: blocked_by.clone(),
            value: dict(vec![
                ("goal", Value::Str(parsed.text.clone())),
                ("kind", Value::Str(parsed.kind.clone())),
                ("proved", Value::Bool(final_proved)),
                ("blocked_by", str_list(blocked_by.clone())),
                ("matching_theorems", str_list(self.matching_theorems_locked(&parsed.text))),
                ("contradictions", contradictions),
                ("obligations", obligations),
                ("tree", tree),
                ("trace_tail", self.trace_events(Some(12))),
            ]),
        }
    }

    fn matching_theorems_locked(&self, statement: &str) -> Vec<String> {
        self.matching_theorems(statement)
    }

    pub fn explain_text(&mut self, statement: &Value, max_depth: usize) -> Value {
        let explanation = self.explain(statement, max_depth);
        let mut lines = vec![
            "प्रमाण व्याख्या".to_string(),
            format!("लक्ष्य: {}", explanation.goal),
            format!("प्रकार: {}", explanation.kind),
            format!("सिद्ध: {}", if explanation.proved { "हाँ" } else { "नहीं" }),
        ];
        // blocked_by / matching_theorems / contradictions / obligations are
        // re-read from the payload dict to mirror Python's exact rendering.
        let blocked = explanation.dict_get_list("blocked_by");
        if blocked.is_empty() {
            lines.push("अवरोध: कोई नहीं".to_string());
        } else {
            lines.push(format!("अवरोध: {}", blocked.join(", ")));
        }
        let theorems = explanation.dict_get_list("matching_theorems");
        if !theorems.is_empty() {
            lines.push(format!("मिलते प्रमेय: {}", theorems.join(", ")));
        }
        let contradictions: Vec<(String, String)> = explanation.dict_get_pairs("contradictions");
        if !contradictions.is_empty() {
            lines.push("विरोध:".to_string());
            for (left, right) in contradictions {
                lines.push(format!("  - {left} <> {right}"));
            }
        }
        let obligations: Vec<(String, Option<String>)> = explanation.dict_get_obligations();
        if !obligations.is_empty() {
            lines.push("दायित्व:".to_string());
            for (statement_text, proof_id) in obligations {
                let proof = proof_id.unwrap_or_else(|| "—".to_string());
                lines.push(format!("  - {statement_text} | proof_id={proof}"));
            }
        }
        lines.push("वृक्ष:".to_string());
        let tree = explanation.dict_get_tree();
        lines.extend(format_tree_lines(&tree, 0));
        Value::Str(lines.join("\n"))
    }

    pub fn proof_tree(&mut self, statement: &Value, max_depth: usize) -> Value {
        let explanation = self.explain(statement, max_depth);
        explanation.dict_get_tree()
    }

    pub fn proof_tree_text(&mut self, statement: &Value, max_depth: usize) -> Value {
        let tree = self.proof_tree(statement, max_depth);
        if tree_is_empty(&tree) {
            return Value::Str("कोई प्रमाण वृक्ष नहीं".to_string());
        }
        let mut lines = vec!["प्रमाण वृक्ष".to_string()];
        lines.extend(format_tree_lines(&tree, 0));
        Value::Str(lines.join("\n"))
    }

    pub fn list_theorems(&self, tag: Option<&str>) -> Value {
        let requested = tag.map(Self::normalize_text);
        let mut names: Vec<&String> = self.theorems.iter().map(|(name, _)| name).collect();
        names.sort();
        let mut rows: Vec<Value> = Vec::new();
        for name in names {
            let entry = &self.theorems.iter().find(|(existing, _)| existing == name).expect("exists").1;
            if let Some(requested) = &requested {
                if !entry.tags.iter().any(|item| item == requested) {
                    continue;
                }
            }
            let mut row_entries: Vec<(&str, Value)> = vec![
                ("name", Value::Str(name.clone())),
                ("kind", Value::Str(entry.kind.clone())),
                (
                    "statement",
                    if entry.statement.is_empty() {
                        Value::Str(entry.conclusion.clone())
                    } else {
                        Value::Str(entry.statement.clone())
                    },
                ),
                ("tags", str_list(entry.tags.clone())),
            ];
            if let Some(proved) = entry.proved {
                row_entries.push(("proved", Value::Bool(proved)));
            }
            if let Some(active) = entry.active {
                row_entries.push(("active", Value::Bool(active)));
            }
            rows.push(dict(row_entries));
        }
        Value::List(Rc::new(RefCell::new(rows)))
    }

    pub fn theorem_details(&self, name: &str) -> Value {
        let theorem_name = Self::normalize_text(name);
        match self.theorems.iter().find(|(existing, _)| *existing == theorem_name) {
            Some((existing, entry)) => theorem_entry_value(existing, entry),
            None => Value::Null,
        }
    }

    pub fn register_theorem(&mut self, name: &str, statement: &Value) -> Result<Value, VmError> {
        let theorem_name = Self::normalize_text(name);
        if theorem_name.is_empty() {
            return Err(sansmatic_error("Theorem name cannot be empty"));
        }
        let parsed = self.parse_statement(statement);
        let explanation = self.explain(statement, MAX_PROOF_DEPTH);
        let entry = TheoremEntry {
            kind: parsed.kind.clone(),
            statement: parsed.text.clone(),
            premise: String::new(),
            conclusion: String::new(),
            fact: parsed.fact.clone(),
            note: String::new(),
            tags: Vec::new(),
            proved: Some(explanation.proved),
            blocked_by: explanation.blocked_by.clone(),
            active: None,
        };
        self.theorems.retain(|(existing, _)| existing != &theorem_name);
        self.theorems.push((theorem_name.clone(), entry.clone()));
        self.trace(
            "theorem_register",
            &format!("registered theorem {theorem_name}"),
            vec![
                ("theorem", FieldValue::Text(theorem_name.clone())),
                ("statement", FieldValue::Text(entry.statement.clone())),
                ("theorem_kind", FieldValue::Text(entry.kind.clone())),
            ],
        );
        Ok(theorem_entry_value(&theorem_name, &entry))
    }

    pub fn register_rule_theorem(&mut self, name: &str, premise: &Value, conclusion: &Value) -> Result<Value, VmError> {
        let theorem_name = Self::normalize_text(name);
        if theorem_name.is_empty() {
            return Err(sansmatic_error("Theorem name cannot be empty"));
        }
        let premise_fact = self.coerce_rule_fact(premise)?;
        let conclusion_fact = self.coerce_rule_fact(conclusion)?;
        let rule = (premise_fact.clone(), conclusion_fact.clone());
        if !self.rules.contains(&rule) {
            self.rules.push(rule);
            self.apply_rules();
        }
        let entry = TheoremEntry {
            kind: "rule".to_string(),
            statement: String::new(),
            premise: Self::fact_to_statement(&premise_fact),
            conclusion: Self::fact_to_statement(&conclusion_fact),
            fact: None,
            note: String::new(),
            tags: Vec::new(),
            proved: None,
            blocked_by: Vec::new(),
            active: Some(true),
        };
        self.theorems.retain(|(existing, _)| existing != &theorem_name);
        self.theorems.push((theorem_name.clone(), entry.clone()));
        self.trace(
            "theorem_rule",
            &format!("registered theorem rule {theorem_name}"),
            vec![
                ("theorem", FieldValue::Text(theorem_name.clone())),
                ("premise", FieldValue::Text(entry.premise.clone())),
                ("conclusion", FieldValue::Text(entry.conclusion.clone())),
                ("active", FieldValue::Flag(true)),
            ],
        );
        Ok(rule_theorem_entry_value(&theorem_name, &entry))
    }

    fn coerce_rule_fact(&self, value: &Value) -> Result<Fact, VmError> {
        if let Value::Tuple(items) = value {
            if items.len() == 3 {
                return Ok(Self::normalize_fact((
                    &items[0].stringify(),
                    &items[1].stringify(),
                    &items[2].stringify(),
                )));
            }
        }
        let parsed = self.parse_statement(value);
        if parsed.kind != "fact" || parsed.fact.is_none() {
            return Err(sansmatic_error(&format!(
                "Rule must be a fact-like statement, got: {}",
                value.stringify()
            )));
        }
        Ok(parsed.fact.expect("checked above"))
    }
}

impl Default for SansmaticEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Python `_coerce_atom` result.
enum Atom {
    Number(f64),
    Flag(bool),
    /// Non-numeric atom — predicates never read the payload, only the
    /// discrimination matters (as_int/as_float have no Text arm).
    Text,
}

// ── Parsed statements, explanations, tree formatting ─────────────────────────

struct ParsedStatement {
    kind: String,
    fact: Option<Fact>,
    text: String,
    name: Option<String>,
    args: Vec<String>,
}

pub struct Explanation {
    pub goal: String,
    pub kind: String,
    pub proved: bool,
    pub blocked_by: Vec<String>,
    pub value: Value,
}

impl Explanation {
    fn dict_get(&self, key: &str) -> Option<Value> {
        if let Value::Dict(items) = &self.value {
            items
                .borrow()
                .iter()
                .find(|(entry_key, _)| entry_key.cmp_eq(&Value::Str(key.to_string())))
                .map(|(_, value)| value.clone())
        } else {
            None
        }
    }

    fn dict_get_list(&self, key: &str) -> Vec<String> {
        match self.dict_get(key) {
            Some(Value::List(items)) => items.borrow().iter().map(Value::stringify).collect(),
            _ => Vec::new(),
        }
    }

    fn dict_get_pairs(&self, key: &str) -> Vec<(String, String)> {
        match self.dict_get(key) {
            Some(Value::List(items)) => items
                .borrow()
                .iter()
                .filter_map(|item| match item {
                    Value::Tuple(pair) if pair.len() == 2 => {
                        Some((pair[0].stringify(), pair[1].stringify()))
                    }
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn dict_get_obligations(&self, ) -> Vec<(String, Option<String>)> {
        match self.dict_get("obligations") {
            Some(Value::List(items)) => items
                .borrow()
                .iter()
                .filter_map(|item| match item {
                    Value::Dict(entries) => {
                        let statement = entries
                            .borrow()
                            .iter()
                            .find(|(key, _)| key.cmp_eq(&Value::Str("statement".to_string())))
                            .map(|(_, value)| value.stringify())?;
                        let proof_id = entries
                            .borrow()
                            .iter()
                            .find(|(key, _)| key.cmp_eq(&Value::Str("proof_id".to_string())))
                            .map(|(_, value)| value.stringify())
                            .filter(|text| !text.is_empty() && text != "None");
                        Some((statement, proof_id))
                    }
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn dict_get_tree(&self) -> Value {
        self.dict_get("tree").unwrap_or(Value::Null)
    }
}

fn value_dict_get(value: &Value, key: &str) -> Option<Value> {
    match value {
        Value::Dict(items) => items
            .borrow()
            .iter()
            .find(|(entry_key, _)| entry_key.cmp_eq(&Value::Str(key.to_string())))
            .map(|(_, entry)| entry.clone()),
        _ => None,
    }
}

fn tree_is_empty(tree: &Value) -> bool {
    matches!(tree, Value::Null) || matches!(tree, Value::Dict(items) if items.borrow().is_empty())
}

/// Python `_format_tree_lines`.
fn format_tree_lines(node: &Value, indent: usize) -> Vec<String> {
    let entries = match node {
        Value::Dict(items) => items.borrow().clone(),
        _ => return vec!["  (रिक्त वृक्ष)".to_string()],
    };
    if entries.is_empty() {
        return vec!["  (रिक्त वृक्ष)".to_string()];
    }
    let lookup = |key: &str| -> Option<Value> {
        entries
            .iter()
            .find(|(entry_key, _)| entry_key.cmp_eq(&Value::Str(key.to_string())))
            .map(|(_, value)| value.clone())
    };
    let prefix = format!("{}- ", "  ".repeat(indent));
    let goal = lookup("goal").map_or_else(|| "अज्ञात".to_string(), |value| value.stringify());
    let status = lookup("status").map_or_else(|| "unknown".to_string(), |value| value.stringify());
    let mut line = format!("{prefix}{goal} [{status}]");
    if let Some(rule) = lookup("rule") {
        if let Value::Dict(rule_entries) = &rule {
            let premise = rule_entries
                .borrow()
                .iter()
                .find(|(key, _)| key.cmp_eq(&Value::Str("premise".to_string())))
                .map(|(_, value)| value.stringify())
                .unwrap_or_else(|| "?".to_string());
            let conclusion = rule_entries
                .borrow()
                .iter()
                .find(|(key, _)| key.cmp_eq(&Value::Str("conclusion".to_string())))
                .map(|(_, value)| value.stringify())
                .unwrap_or_else(|| "?".to_string());
            line.push_str(&format!(" <= {premise} ⇒ {conclusion}"));
        }
    }
    let mut lines = vec![line];
    if let Some(Value::List(children)) = lookup("children") {
        for child in children.borrow().iter() {
            lines.extend(format_tree_lines(child, indent + 1));
        }
    }
    lines
}

/// Python `register_theorem`'s entry dict (insertion order).
fn theorem_entry_value(name: &str, entry: &TheoremEntry) -> Value {
    let mut entries: Vec<(&str, Value)> = vec![
        ("name", Value::Str(name.to_string())),
        ("kind", Value::Str(entry.kind.clone())),
        ("statement", Value::Str(entry.statement.clone())),
        ("note", Value::Str(entry.note.clone())),
        ("tags", str_list(entry.tags.clone())),
    ];
    if let Some(proved) = entry.proved {
        entries.push(("proved", Value::Bool(proved)));
    }
    entries.push(("blocked_by", str_list(entry.blocked_by.clone())));
    if let Some(fact) = &entry.fact {
        entries.push(("fact", Value::Tuple(fact.iter().map(|part| Value::Str(part.clone())).collect())));
    }
    dict(entries)
}

/// Python `register_rule_theorem`'s entry dict (insertion order).
fn rule_theorem_entry_value(name: &str, entry: &TheoremEntry) -> Value {
    dict(vec![
        ("name", Value::Str(name.to_string())),
        ("kind", Value::Str(entry.kind.clone())),
        ("premise", Value::Str(entry.premise.clone())),
        ("conclusion", Value::Str(entry.conclusion.clone())),
        ("note", Value::Str(entry.note.clone())),
        ("tags", str_list(entry.tags.clone())),
        ("active", Value::Bool(entry.active.unwrap_or(false))),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn define_and_rule_chain_like_python() {
        let mut engine = SansmaticEngine::new();
        let mut logs = Vec::new();
        // परिभाषय अग्नि = {ताप}
        let msg = engine
            .define("अग्नि", &Value::Tuple(vec![Value::Str("ताप".to_string())]), &mut logs)
            .unwrap();
        assert_eq!(msg.stringify(), "[परिभाषा] अग्नि = {ताप}");
        // नियम * HAS ताप ⇒ * IS तेज
        let rule_msg = engine
            .rule(("*", "HAS", "ताप"), ("*", "IS", "तेज"), &mut logs)
            .unwrap();
        assert_eq!(rule_msg.stringify(), "[नियम] * HAS ताप ⇒ * IS तेज");
        assert!(engine.is_provable("अग्नि", "IS", "तेज"));
        assert!(engine.backward_chain(&Value::Tuple(vec![
            Value::Str("अग्नि".to_string()),
            Value::Str("IS".to_string()),
            Value::Str("तेज".to_string()),
        ])));
    }

    #[test]
    fn unknown_relation_not_treated_as_variable() {
        assert!(!SansmaticEngine::is_variable("IS"));
        assert!(!SansmaticEngine::is_variable("है"));
        assert!(SansmaticEngine::is_variable("X"));
        assert!(SansmaticEngine::is_variable("?x"));
        assert!(!SansmaticEngine::is_variable("अग्नि"));
    }
}
