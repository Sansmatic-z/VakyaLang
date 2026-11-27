// रेगेक्स — hand-rolled backtracking regex engine covering the Python `re`
// subset the stdlib modules use (Python `re` backs the रेगेक्स_* builtins in
// the reference VM).
//
// Supported: literals, `.`, `^`, `$`, character classes `[a-z]` with ranges /
// negation / `\d \w \s` shorthands, escapes `\d \D \w \W \s \S \n \t \r \.`,
// capture groups `(…)` (including non-capturing `(?:…)`), alternation `|`,
// and greedy quantifiers `* + ? {m} {m,} {m,n}`. `matches` mirrors `re.match`
// (anchored at the start, truthiness only); `replace` mirrors `re.sub` with
// `\1`-style group backreferences in the replacement.

#[derive(Debug, Clone)]
enum RegexNode {
    Char(char),
    Any,
    Class { negated: bool, items: Vec<RegexClassItem> },
    Start,
    End,
    Group(Box<RegexNode>, usize),
    Concat(Vec<RegexNode>),
    Alternation(Vec<RegexNode>),
    Repeat { node: Box<RegexNode>, min: usize, max: Option<usize> },
}

#[derive(Debug, Clone)]
enum RegexClassItem {
    Single(char),
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

struct RegexProgram {
    root: RegexNode,
    group_count: usize,
}

fn class_matches(items: &[RegexClassItem], negated: bool, ch: char) -> bool {
    let mut matched = false;
    for item in items {
        let hit = match item {
            RegexClassItem::Single(single) => *single == ch,
            RegexClassItem::Range(start, end) => ch >= *start && ch <= *end,
            RegexClassItem::Digit(neg) => ch.is_ascii_digit() != *neg,
            RegexClassItem::Word(neg) => (ch.is_alphanumeric() || ch == '_') != *neg,
            RegexClassItem::Space(neg) => ch.is_whitespace() != *neg,
        };
        if hit {
            matched = true;
            break;
        }
    }
    matched != negated
}

fn regex_parse(pattern: &str) -> Result<RegexProgram, String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut pos = 0usize;
    let mut group_count = 0usize;
    let root = parse_alternation(&chars, &mut pos, &mut group_count)?;
    if pos != chars.len() {
        return Err(format!("unexpected character at {}", pos));
    }
    Ok(RegexProgram { root, group_count })
}

fn parse_alternation(chars: &[char], pos: &mut usize, groups: &mut usize) -> Result<RegexNode, String> {
    let mut branches = vec![parse_concat(chars, pos, groups)?];
    while *pos < chars.len() && chars[*pos] == '|' {
        *pos += 1;
        branches.push(parse_concat(chars, pos, groups)?);
    }
    if branches.len() == 1 {
        Ok(branches.pop().expect("checked length"))
    } else {
        Ok(RegexNode::Alternation(branches))
    }
}

fn parse_concat(chars: &[char], pos: &mut usize, groups: &mut usize) -> Result<RegexNode, String> {
    let mut nodes: Vec<RegexNode> = Vec::new();
    while *pos < chars.len() && chars[*pos] != '|' && chars[*pos] != ')' {
        let atom = parse_atom(chars, pos, groups)?;
        let atom = parse_quantifier(chars, pos, atom)?;
        nodes.push(atom);
    }
    match nodes.len() {
        0 => Ok(RegexNode::Concat(Vec::new())),
        1 => Ok(nodes.pop().expect("checked length")),
        _ => Ok(RegexNode::Concat(nodes)),
    }
}

fn parse_quantifier(chars: &[char], pos: &mut usize, atom: RegexNode) -> Result<RegexNode, String> {
    if *pos >= chars.len() {
        return Ok(atom);
    }
    let (min, max) = match chars[*pos] {
        '*' => {
            *pos += 1;
            (0usize, None)
        }
        '+' => {
            *pos += 1;
            (1usize, None)
        }
        '?' => {
            *pos += 1;
            (0usize, Some(1usize))
        }
        '{' => {
            let close = match chars[*pos..].iter().position(|ch| *ch == '}') {
                Some(offset) => offset,
                None => return Ok(atom),
            };
            let inner: String = chars[*pos + 1..*pos + close].iter().collect();
            let mut parts = inner.split(',');
            let min_text = parts.next().unwrap_or("").trim();
            if min_text.is_empty() {
                return Ok(atom); // Not a quantifier — literal brace.
            }
            let min: usize = min_text.parse().map_err(|_| "invalid brace quantifier".to_string())?;
            let max = match parts.next().map(str::trim) {
                None => Some(min),
                Some("") => None,
                Some(text) => Some(text.parse::<usize>().map_err(|_| "invalid brace quantifier".to_string())?),
            };
            *pos += close + 1;
            (min, max)
        }
        _ => return Ok(atom),
    };
    Ok(RegexNode::Repeat { node: Box::new(atom), min, max })
}

fn parse_atom(chars: &[char], pos: &mut usize, groups: &mut usize) -> Result<RegexNode, String> {
    let ch = chars[*pos];
    match ch {
        '.' => {
            *pos += 1;
            Ok(RegexNode::Any)
        }
        '^' => {
            *pos += 1;
            Ok(RegexNode::Start)
        }
        '$' => {
            *pos += 1;
            Ok(RegexNode::End)
        }
        '(' => {
            *pos += 1;
            if *pos < chars.len() && chars[*pos] == '?' {
                if *pos + 1 < chars.len() && chars[*pos + 1] == ':' {
                    *pos += 2;
                    let inner = parse_alternation(chars, pos, groups)?;
                    if *pos >= chars.len() || chars[*pos] != ')' {
                        return Err("missing )".to_string());
                    }
                    *pos += 1;
                    return Ok(inner);
                }
                return Err("unsupported (?...) group form".to_string());
            }
            *groups += 1;
            let index = *groups;
            let inner = parse_alternation(chars, pos, groups)?;
            if *pos >= chars.len() || chars[*pos] != ')' {
                return Err("missing )".to_string());
            }
            *pos += 1;
            Ok(RegexNode::Group(Box::new(inner), index))
        }
        '[' => {
            *pos += 1;
            let mut negated = false;
            if *pos < chars.len() && chars[*pos] == '^' {
                negated = true;
                *pos += 1;
            }
            let mut items = Vec::new();
            let mut first = true;
            while *pos < chars.len() && (chars[*pos] != ']' || first) {
                first = false;
                let item_ch = chars[*pos];
                if item_ch == '\\' && *pos + 1 < chars.len() {
                    *pos += 1;
                    match chars[*pos] {
                        'd' => items.push(RegexClassItem::Digit(false)),
                        'D' => items.push(RegexClassItem::Digit(true)),
                        'w' => items.push(RegexClassItem::Word(false)),
                        'W' => items.push(RegexClassItem::Word(true)),
                        's' => items.push(RegexClassItem::Space(false)),
                        'S' => items.push(RegexClassItem::Space(true)),
                        'n' => items.push(RegexClassItem::Single('\n')),
                        't' => items.push(RegexClassItem::Single('\t')),
                        'r' => items.push(RegexClassItem::Single('\r')),
                        escaped => items.push(RegexClassItem::Single(escaped)),
                    }
                    *pos += 1;
                    continue;
                }
                if *pos + 2 < chars.len() && chars[*pos + 1] == '-' && chars[*pos + 2] != ']' {
                    items.push(RegexClassItem::Range(item_ch, chars[*pos + 2]));
                    *pos += 3;
                    continue;
                }
                items.push(RegexClassItem::Single(item_ch));
                *pos += 1;
            }
            if *pos >= chars.len() {
                return Err("unterminated character class".to_string());
            }
            *pos += 1;
            Ok(RegexNode::Class { negated, items })
        }
        '\\' => {
            *pos += 1;
            if *pos >= chars.len() {
                return Err("trailing backslash".to_string());
            }
            let escaped = chars[*pos];
            *pos += 1;
            Ok(match escaped {
                'd' => RegexNode::Class { negated: false, items: vec![RegexClassItem::Digit(false)] },
                'D' => RegexNode::Class { negated: false, items: vec![RegexClassItem::Digit(true)] },
                'w' => RegexNode::Class { negated: false, items: vec![RegexClassItem::Word(false)] },
                'W' => RegexNode::Class { negated: false, items: vec![RegexClassItem::Word(true)] },
                's' => RegexNode::Class { negated: false, items: vec![RegexClassItem::Space(false)] },
                'S' => RegexNode::Class { negated: false, items: vec![RegexClassItem::Space(true)] },
                'n' => RegexNode::Char('\n'),
                't' => RegexNode::Char('\t'),
                'r' => RegexNode::Char('\r'),
                other => RegexNode::Char(other),
            })
        }
        ')' => Err("unbalanced parenthesis".to_string()),
        other => {
            *pos += 1;
            Ok(RegexNode::Char(other))
        }
    }
}

type Groups = Vec<(usize, usize)>;
type Cont<'a> = &'a dyn Fn(usize, &mut Groups) -> Option<Groups>;

fn match_node(node: &RegexNode, text: &[char], pos: usize, cont: Cont, groups: &mut Groups) -> Option<Groups> {
    match node {
        RegexNode::Char(expected) => {
            if pos < text.len() && text[pos] == *expected {
                cont(pos + 1, groups)
            } else {
                None
            }
        }
        RegexNode::Any => {
            if pos < text.len() && text[pos] != '\n' {
                cont(pos + 1, groups)
            } else {
                None
            }
        }
        RegexNode::Class { negated, items } => {
            if pos < text.len() && class_matches(items, *negated, text[pos]) {
                cont(pos + 1, groups)
            } else {
                None
            }
        }
        RegexNode::Start => {
            if pos == 0 {
                cont(pos, groups)
            } else {
                None
            }
        }
        RegexNode::End => {
            if pos == text.len() {
                cont(pos, groups)
            } else {
                None
            }
        }
        RegexNode::Group(inner, index) => {
            let index = *index;
            match_node(inner, text, pos, &|next_pos, current| {
                let mut updated = current.clone();
                while updated.len() < index {
                    updated.push((0, 0));
                }
                updated[index - 1] = (pos, next_pos);
                cont(next_pos, &mut updated)
            }, groups)
        }
        RegexNode::Concat(nodes) => match_concat(nodes, text, pos, cont, groups),
        RegexNode::Alternation(branches) => {
            for branch in branches {
                if let Some(result) = match_node(branch, text, pos, cont, groups) {
                    return Some(result);
                }
            }
            None
        }
        RegexNode::Repeat { node: inner, min, max } => {
            match_repeat(inner, *min, *max, 0, text, pos, cont, groups)
        }
    }
}

fn match_concat(nodes: &[RegexNode], text: &[char], pos: usize, cont: Cont, groups: &mut Groups) -> Option<Groups> {
    match nodes.split_first() {
        None => cont(pos, groups),
        Some((first, rest)) => match_node(first, text, pos, &|next_pos, current| {
            match_concat(rest, text, next_pos, cont, current)
        }, groups),
    }
}

#[allow(clippy::too_many_arguments)]
fn match_repeat(
    inner: &RegexNode,
    min: usize,
    max: Option<usize>,
    count: usize,
    text: &[char],
    pos: usize,
    cont: Cont,
    groups: &mut Groups,
) -> Option<Groups> {
    let can_repeat = max.map(|limit| count < limit).unwrap_or(true);
    if can_repeat {
        let result = match_node(inner, text, pos, &|next_pos, current| {
            if next_pos == pos {
                // Zero-width iteration: stop expanding like Python does.
                if count + 1 >= min {
                    return cont(next_pos, current);
                }
                return None;
            }
            match_repeat(inner, min, max, count + 1, text, next_pos, cont, current)
        }, groups);
        if result.is_some() {
            return result;
        }
    }
    if count >= min {
        cont(pos, groups)
    } else {
        None
    }
}

fn find_match_at(program: &RegexProgram, text: &[char], start: usize) -> Option<(usize, Groups)> {
    let mut groups: Groups = Vec::new();
    let end_cell = std::cell::Cell::new(None::<usize>);
    let result = match_node(&program.root, text, start, &|end_pos, current| {
        end_cell.set(Some(end_pos));
        let mut capture = current.clone();
        while capture.len() < program.group_count {
            capture.push((0, 0));
        }
        Some(capture)
    }, &mut groups);
    result.map(|mut captured| {
        while captured.len() < program.group_count {
            captured.push((0, 0));
        }
        (end_cell.get().unwrap_or(start), captured)
    })
}

/// Python `re.match` — anchored at the start; truthiness only.
pub fn matches(pattern: &str, text: &str) -> bool {
    let program = match regex_parse(pattern) {
        Ok(program) => program,
        Err(_) => return false,
    };
    let chars: Vec<char> = text.chars().collect();
    find_match_at(&program, &chars, 0).is_some()
}

/// Python `re.sub(pattern, repl, string)` — replace all non-overlapping
/// matches; `\1`..`\9` in the replacement reference captured groups.
pub fn replace(pattern: &str, replacement: &str, text: &str) -> String {
    let program = match regex_parse(pattern) {
        Ok(program) => program,
        Err(_) => return text.to_string(),
    };
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut cursor = 0usize;
    loop {
        let mut found: Option<(usize, usize, Groups)> = None;
        for start in cursor..=chars.len() {
            if let Some((end, groups)) = find_match_at(&program, &chars, start) {
                found = Some((start, end, groups));
                break;
            }
        }
        let (start, end, groups) = match found {
            Some(result) => result,
            None => break,
        };
        for ch in &chars[cursor..start] {
            out.push(*ch);
        }
        out.push_str(&expand_replacement(replacement, &chars, &groups));
        if end == start {
            // Zero-width match: copy one char to progress (Python semantics).
            if start < chars.len() {
                out.push(chars[start]);
            }
            cursor = start + 1;
        } else {
            cursor = end;
        }
        if cursor > chars.len() {
            break;
        }
    }
    for ch in &chars[cursor.min(chars.len())..] {
        out.push(*ch);
    }
    out
}

fn expand_replacement(replacement: &str, chars: &[char], groups: &Groups) -> String {
    let mut out = String::new();
    let repl: Vec<char> = replacement.chars().collect();
    let mut i = 0;
    while i < repl.len() {
        if repl[i] == '\\' && i + 1 < repl.len() {
            let next = repl[i + 1];
            if let Ok(index) = next.to_string().parse::<usize>() {
                if index >= 1 {
                    if let Some((start, stop)) = groups.get(index - 1) {
                        for ch in &chars[*start..*stop] {
                            out.push(*ch);
                        }
                    }
                    i += 2;
                    continue;
                }
            }
            out.push(next);
            i += 2;
            continue;
        }
        out.push(repl[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_python_re_match_reference() {
        // Reference values computed against CPython's re.match.
        assert!(matches(r"\d+", "123abc"));
        assert!(matches(r"[a-z]+", "hello"));
        assert!(!matches(r"[a-z]+", "Hello"));
        assert!(matches(r"h.llo", "hello"));
        assert!(matches(r"^hello$", "hello"));
        assert!(matches(r"(ab|cd)+", "abcdab"));
        assert!(!matches(r"x+", ""));
        assert!(matches(r"x*", ""));
        assert!(matches(r"\w+@\w+\.com", "user@example.com"));
        assert!(!matches(r"^\d+$", "12a"));
    }

    #[test]
    fn replace_python_re_sub_reference() {
        // Reference values computed against CPython's re.sub.
        assert_eq!(replace(r"\d+", "#", "a1b22c333"), "a#b#c#");
        assert_eq!(replace(r"(\w+)@example\.com", r"\1@x.org", "raj@example.com"), "raj@x.org");
        assert_eq!(replace(r"o", "0", "foo"), "f00");
        assert_eq!(replace(r"z", "0", "foo"), "foo");
        assert_eq!(replace(r"\s+", "_", "a b\tc"), "a_b_c");
        // CPython: re.sub(r'a*', '-', 'bab') == '-b--b-' (empty match at the
        // trailing 'b' position emits the replacement and copies the char).
        assert_eq!(replace(r"a*", "-", "bab"), "-b--b-");
    }

    #[test]
    fn classes_and_quantifiers() {
        assert!(matches(r"[0-9]{3}", "123"));
        assert!(!matches(r"[0-9]{3}", "12"));
        assert!(matches(r"[^a-z]+", "ABC"));
        assert!(matches(r"(?:ab)+", "abab"));
        assert!(matches(r"a{2,}", "aaa"));
    }
}
