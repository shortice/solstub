//! Best-effort extraction of C++ signatures for plain sol2 registration code.
//!
//! This is deliberately syntactic. It does not compile C++ and does not need
//! any solstub headers. Comments stay descriptive; types come from the code.

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Signature {
    pub params: Vec<(String, String)>,
    pub result: String,
}

/// Find a lambda parameter list: `[](int a, std::string b) { ... }` or
/// `[&](auto x) -> int { ... }`.
pub fn lambda_signature(text: &str) -> Option<Signature> {
    let open = text.find('[')?;
    let after_bracket = &text[open + 1..];
    let close = after_bracket.find(']')?;
    let rest = after_bracket[close + 1..].trim_start();
    let paren_open = rest.strip_prefix('(')?;
    let paren_close = paren_open.find(')')?;
    let params = parse_params(&paren_open[..paren_close]);
    let tail = paren_open[paren_close + 1..].trim_start();
    let result = tail
        .strip_prefix("->")
        .map(|s| s.trim_start().split(|c: char| c == '{' || c == ';').next().unwrap_or("").trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            let body = tail.find('{').map(|i| &tail[i + 1..]).unwrap_or("");
            infer_return(body).unwrap_or_else(|| {
                let body_trim = body.trim();
                for (n, t) in &params {
                    if body_trim.starts_with(&format!("return {}", n)) {
                        return t.clone();
                    }
                }
                "void".into()
            })
        });
    Some(Signature { params, result })
}

/// All lambda signatures in a `sol::overload(...)` argument list.
pub fn lambda_signatures(text: &str) -> Vec<Signature> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(pos) = rest.find('[') {
        if let Some(sig) = lambda_signature(&rest[pos..]) {
            out.push(sig);
            rest = &rest[pos + 1..];
        } else {
            rest = &rest[pos + 1..];
        }
    }
    out
}

/// Find a free function definition such as `int clamp(int v, int lo, int hi) { ... }`.
pub fn free_function(source: &str, name: &str) -> Option<Signature> {
    let lines: Vec<&str> = source.lines().collect();
    for (i, raw) in lines.iter().enumerate() {
        let line = strip_comment(raw).trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let name = clean_member(name);
        let Some(pos) = find_word(line, name) else { continue; };
        let before = line[..pos].trim();
        if before.ends_with('.') || before.ends_with("::") || before.ends_with("&") { continue; }
        let after = line[pos + name.len()..].trim_start();
        let Some(paren_open) = after.strip_prefix('(') else { continue; };
        let Some(paren_close) = paren_open.find(')') else { continue; };
        let tail = paren_open[paren_close + 1..].trim_start();
        let result = tail
            .strip_prefix("->")
            .map(|s| s.trim_start().split('{').next().unwrap_or("").trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| before.rsplit(|c: char| c.is_whitespace() || c == '*' || c == '&').next().unwrap_or("").to_owned());
        let mut body = tail.find('{').map(|b| tail[b + 1..].to_owned()).unwrap_or_default();
        for next in lines.iter().skip(i + 1) {
            body.push('\n');
            body.push_str(next);
            if next.contains('}') { break; }
        }
        let result = if result.is_empty() { infer_return(&body).unwrap_or_else(|| "void".into()) } else { result };
        return Some(Signature { params: parse_params(&paren_open[..paren_close]), result });
    }
    None
}

/// Infer a usertype member from its definition in a struct/class.
/// Returns `Some((type, is_method))`.
pub fn class_member(source: &str, class: &str, member: &str) -> Option<(String, bool, Vec<(String, String)>)> {
    // `Mem<int>` -> `Mem` for lookup in `template <typename T> struct Mem`.
    let class = class.split('<').next().unwrap_or(class).trim();
    let lines: Vec<&str> = source.lines().collect();
    let mut in_class = false;
    let mut depth = 0i32;
    for raw in &lines {
        let line = strip_comment(raw).trim();
        if !in_class {
            if line.contains(class) && (line.starts_with("struct ") || line.starts_with("class ")) {
                in_class = true;
                depth = line.chars().filter(|&c| c == '{').count() as i32
                    - line.chars().filter(|&c| c == '}').count() as i32;
                let trimmed = line.trim_end_matches(';').trim();
                let member = clean_member(member);
        if let Some(pos) = find_word(trimmed, member) {
                    let after = trimmed[pos + member.len()..].trim_start();
                    let before = trimmed[..pos].trim();
                    let before = before.rsplit('{').next().unwrap_or(before).trim();
                    let ty = if before.contains(',') {
                        before.split_whitespace().next()
                    } else {
                        before.split_whitespace().last()
                    };
                    if let Some(ty) = ty {
                        if !after.starts_with('(') { return Some((ty.to_owned(), false, vec![])); }
                    }
                }
                if depth <= 0 { in_class = false; }
            }
            continue;
        }
        depth += line.chars().filter(|&c| c == '{').count() as i32;
        depth -= line.chars().filter(|&c| c == '}').count() as i32;
        if depth <= 0 { in_class = false; continue; }
        let trimmed = line.trim_end_matches(';').trim();
        let member = clean_member(member);
        if let Some(pos) = find_word(trimmed, member) {
            let after = trimmed[pos + member.len()..].trim_start();
            if after.starts_with('(') {
                let result = trimmed[..pos].trim().split_whitespace().last().unwrap_or("void").to_owned();
                let params = if after.starts_with('(') {
                    if let Some(close) = after.find(')') {
                        parse_params(&after[1..close])
                    } else { vec![] }
                } else { vec![] };
                return Some((result, true, params));
            }
            if after.starts_with(',') {
                let before = trimmed[..pos].trim();
                let ty = if before.contains(',') {
                    before.split_whitespace().next().unwrap_or("any")
                } else {
                    before.split_whitespace().last().unwrap_or("any")
                };
                return Some((ty.to_owned(), false, vec![]));
            }
            if after.starts_with('=') {
                let value = after.trim_start_matches('=').trim();
                let ty = if value.parse::<f64>().is_ok() {
                    if value.contains('.') { "double" } else { "int" }
                } else if value.starts_with('"') {
                    "std::string"
                } else if value == "true" || value == "false" {
                    "bool"
                } else {
                    value.split('{').next().unwrap_or("").trim()
                };
                return Some((ty.to_owned(), false, vec![]));
            }
            let before = trimmed[..pos].trim();
            if let Some(ty) = before.split_whitespace().last() {
                return Some((ty.to_owned(), false, vec![]));
            }
        }
    }
    None
}

/// Guess the return type from `return expr;` inside a body.
fn infer_return(body: &str) -> Option<String> {
    for raw in body.lines() {
        let line = strip_comment(raw).trim();
        let Some(rest) = line.strip_prefix("return ") else { continue; };
        let expr = rest.trim();
        let expr = expr.split(';').next().unwrap_or(expr).trim();
        if expr.is_empty() { continue; }
        let ty = if expr.parse::<i64>().is_ok() { "int" }
            else if expr.parse::<f64>().is_ok() { "double" }
            else if expr == "true" || expr == "false" { "bool" }
            else if expr.starts_with('"') { "std::string" }
            else if expr.contains('*') || expr.contains('+') || expr.contains('-') || expr.contains('/') {
                "int"
            }
            else { return None };
        return Some(ty.to_owned());
    }
    None
}

pub fn parse_params(text: &str) -> Vec<(String, String)> {
    split_top(text).into_iter().filter_map(|p| {
        let p = p.trim();
        let p = p.split_once('=').map(|(l, _)| l.trim()).unwrap_or(p);
        if p.is_empty() || p == "void" { return None; }
        if p.starts_with("sol::") && p.contains("state") { return None; }
        let (ty, name) = if let Some((a, b)) = p.rsplit_once(|c: char| c.is_whitespace()) {
            let mut ty = a.trim().to_owned();
            if let Some(rest) = ty.strip_prefix("const ") { ty = rest.trim().to_owned(); }
            while ty.ends_with('&') || ty.ends_with(" const") {
                ty = ty.trim_end_matches('&').trim_end_matches(" const").trim().to_owned();
            }
            (ty, b.trim().trim_start_matches('&').to_owned())
        } else {
            (p.trim_start_matches("struct ").trim_start_matches("class ").to_owned(), "arg".into())
        };
        Some((name, ty))
    }).collect()
}

fn split_top(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (i, c) in text.char_indices() {
        match c {
            '<' | '(' | '[' | '{' => depth += 1,
            '>' | ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => { out.push(&text[start..i]); start = i + 1; }
            _ => {}
        }
    }
    out.push(&text[start..]);
    out
}

pub fn clean_member(s: &str) -> &str {
    s.trim().trim_end_matches(|c: char| c == ';' || c == ')' || c == ',' || c == '}').trim()
}

pub fn find_word(line: &str, name: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(pos) = line[start..].find(name) {
        let idx = start + pos;
        let before_ok = idx == 0 || !line[..idx].chars().last().is_some_and(|c| c.is_alphanumeric() || c == '_');
        let after = line[idx + name.len()..].chars().next();
        let after_ok = after.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        if before_ok && after_ok { return Some(idx); }
        start = idx + name.len();
    }
    None
}

fn strip_comment(raw: &str) -> &str {
    raw.split("//").next().unwrap_or(raw).split("/*").next().unwrap_or(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lambda_params_and_result() {
        let sig = lambda_signature("[](std::string name, int count) { return 42; }").unwrap();
        assert_eq!(sig.params, vec![("name".into(), "std::string".into()), ("count".into(), "int".into())]);
        assert_eq!(sig.result, "int");
    }

    #[test]
    fn free_function_signature() {
        let src = "int clamp(int value, int low, int high) {\n return value;\n}\n";
        let sig = free_function(src, "clamp").unwrap();
        assert_eq!(sig.result, "int");
        assert_eq!(sig.params.len(), 3);
    }

    #[test]
    fn struct_member_type() {
        let src = "struct Config { int width = 800; std::string name; };";
        assert_eq!(class_member(src, "Config", "width"), Some(("int".into(), false, vec![])));
        assert_eq!(class_member(src, "Config", "name"), Some(("std::string".into(), false, vec![])));
    }
}

/// Read explicit enumerator values from `enum class X { A = 1, B = 10 };`.
pub fn enum_values(source: &str, name: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let rest = source;
    let needle = format!("enum class {}", name);
    while let Some(pos) = rest.find(&needle) {
        let after = &rest[pos + needle.len()..];
        let Some(open) = after.find('{') else { break; };
        let Some(close) = after.find('}') else { break; };
        let body = &after[open + 1..close];
        let mut next = 0i64;
        for part in split_top(body) {
            let part = part.trim();
            if part.is_empty() { continue; }
            if let Some((key, value)) = part.split_once('=') {
                let v = value.trim().trim_end_matches(',').trim().to_owned();
                out.insert(key.trim().to_owned(), v.clone());
                if let Ok(n) = v.parse::<i64>() { next = n + 1; }
            } else {
                out.insert(part.trim_end_matches(',').trim().to_owned(), next.to_string());
                next += 1;
            }
        }
        break;
    }
    out
}

/// Function names referenced by `sol::overload(&one, &two, ...)`.
pub fn overload_function_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(start) = text.find("sol::overload") else { return out; };
    let after = &text[start + "sol::overload".len()..];
    let Some(open) = after.find('(') else { return out; };
    let inner = &after[open + 1..];
    let mut depth = 1i32;
    let mut end = inner.len();
    for (i, c) in inner.char_indices() {
        match c { '(' => depth += 1, ')' => { depth -= 1; if depth == 0 { end = i; break; } }, _ => {} }
    }
    for part in split_top(&inner[..end]) {
        let token = part.trim().trim_start_matches('&').trim();
        let name = token.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or("");
        if !name.is_empty() { out.push(name.to_owned()); }
    }
    out
}

/// Guess a C++ type from an expression, used for simple `lua.set` constants.
pub fn infer_type(value: &str) -> String {
    let v = value.trim();
    if v.parse::<i64>().is_ok() { "int".into() }
    else if v.parse::<f64>().is_ok() { "double".into() }
    else if v == "true" || v == "false" { "bool".into() }
    else if v.starts_with('"') { "std::string".into() }
    else { "any".into() }
}

/// Literal value for a constant registration.
pub fn constant_value(value: &str) -> String {
    let v = value.trim().trim_end_matches(';').trim();
    if let Some(pos) = v.rfind(',') {
        v[pos + 1..].trim().trim_end_matches(')').trim().to_owned()
    } else { v.to_owned() }
}
