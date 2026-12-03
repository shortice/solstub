//! Lightweight parser for plain sol2 registration code.
//!
//! This is intentionally syntactic, not a C++ compiler. The host file must
//! declare its API with ordinary sol2 calls; no runtime helpers are
//! needed. Comments can enrich signatures:
//!
//!   /// Description of the function
//!   /// @param name std::string
//!   /// @return std::string
//!   state.set_function("greet", [](std::string name) { ... });
//!
//!   /// @type int
//!   /// @readonly
//!   state.new_usertype\<Counter\>("Counter", "value", &Counter::value);

use anyhow::{Context, Result};
use std::collections::BTreeMap;

use crate::model::{Api, Constant, Field, Function, Param, TypeDef};

impl FunMeta {
    fn from_lines(lines: &[String]) -> Self {
        let mut temp = PendingComments { lines: lines.to_vec() };
        temp.take_fun("member")
    }
}

#[derive(Debug, Default, Clone)]
struct FunMeta {
    doc: String,
    params: Vec<Param>,
    result: String,
    see: Vec<String>,
}

#[derive(Debug, Default, Clone)]
struct FieldMeta {
    doc: String,
    ty: String,
    read_only: bool,
}

impl FieldMeta {
    fn from_lines(lines: &[String], name: &str, fallback_ty: &str) -> Self {
        let mut temp = PendingComments { lines: lines.to_vec() };
        temp.take_field(name, fallback_ty)
    }
}

#[derive(Debug, Default, Clone)]
struct PendingComments {
    lines: Vec<String>,
}

impl PendingComments {
    fn take_fun(&mut self, _fallback_name: &str) -> FunMeta {
        let mut meta = FunMeta { result: "any".into(), ..FunMeta::default() };
        let mut doc = Vec::new();
        meta.see.clear();
        for line in self.lines.drain(..) {
            let text = line.trim().trim_start_matches("///").trim_start();
            if let Some(rest) = text.strip_prefix("@param ").or_else(|| text.strip_prefix("param ")) {
                let mut parts = rest.splitn(2, char::is_whitespace);
                let name = parts.next().unwrap_or("arg").trim().to_owned();
                let ty = parts.next().unwrap_or("any").trim().to_owned();
                if meta.params.iter().any(|p| p.name == name) { continue; }
                let optional = ty.ends_with('?');
                let ty = ty.trim_end_matches('?').to_owned();
                meta.params.push(Param { name, ty, optional });
            } else if let Some(rest) = text.strip_prefix("@return ").or_else(|| text.strip_prefix("return ")) {
                meta.result = rest.trim().to_owned();
            } else if let Some(rest) = text.strip_prefix("@see ").or_else(|| text.strip_prefix("see ")) {
                let value = rest.trim().to_owned();
                if !value.is_empty() && !meta.see.contains(&value) { meta.see.push(value); }
            } else if !text.starts_with('@') && !text.is_empty() {
                doc.push(text.to_owned());
            }
        }
        if meta.params.is_empty() {
            meta.params.push(Param {
                name: "arg1".into(),
                ty: "any".into(),
                optional: true,
            });
        }
        if doc.is_empty() {
            meta.doc = String::new();
        } else {
            let mut seen = std::collections::BTreeSet::new();
            let unique: Vec<String> = doc.into_iter().filter(|line| seen.insert(line.clone())).collect();
            meta.doc = unique.join("\n");
        }
        meta
    }

    fn take_field(&mut self, _fallback_name: &str, kind_hint: &str) -> FieldMeta {
        let mut meta = FieldMeta { ty: kind_hint.to_owned(), ..FieldMeta::default() };
        let mut doc = Vec::new();
        for line in self.lines.drain(..) {
            let text = line.trim().trim_start_matches("///").trim_start();
            if let Some(rest) = text.strip_prefix("@type ").or_else(|| text.strip_prefix("type ")) {
                meta.ty = rest.trim().to_owned();
            } else if text == "@readonly" || text == "readonly" {
                meta.read_only = true;
            } else if !text.starts_with('@') && !text.is_empty() {
                doc.push(text.to_owned());
            }
        }
        meta.doc = if doc.is_empty() { String::new() } else { doc.join("\n") };
        meta
    }
}

fn apply_fun_signature(meta: &mut FunMeta, sig: &crate::cpp_signature::Signature) {
    if meta.params.iter().any(|p| p.ty != "any") { return; }
    let mut params: Vec<Param> = sig.params.iter().map(|(name, ty)| Param {
        name: name.clone(), ty: ty.clone(), optional: false,
    }).collect();
    if params.is_empty() {
        params.push(Param { name: "arg1".into(), ty: "any".into(), optional: true });
    }
    meta.params = params;
    meta.result = sig.result.clone();
}

/// Detect a free/member function definition and return its plain name.
fn declared_function(source: &str, line: &str) -> Option<(String, crate::cpp_signature::Signature)> {
    let code = line.split('{').next().unwrap_or(line).trim();
    let open = code.find('(')?;
    let close = code.rfind(')')?;
    if close < open { return None; }
    let before = code[..open].trim();
    let last = before.rsplit(|c: char| c.is_whitespace() || c == '*' || c == '&' || c == ':').next()?;
    if last.is_empty() || last.starts_with("if") || last.starts_with("for") || last.starts_with("while") || last.starts_with("switch") { return None; }
    let sig = crate::cpp_signature::free_function(source, last)?;
    Some((last.to_owned(), sig))
}

fn line_doc(text: &str) -> Option<String> {
    let t = text.trim();
    if t.starts_with("///") {
        // code_lines keeps comments verbatim; strip marker and any leading slashes.
        Some(t.trim_start_matches("///").trim_start().to_owned())
    } else if t.starts_with("//") {
        let inner = t.trim_start_matches("//").trim_start();
        if inner.starts_with('@') || inner.starts_with("param ") || inner.starts_with("return ") {
            Some(inner.to_owned())
        } else {
            None
        }
    } else {
        None
    }
}

fn bracket_keys(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let after = rest[open + 1..].trim_start();
        if let Some(q) = after.chars().next() {
            if q == '"' || q == '\'' {
                if let Some(end) = after[1..].find(q) {
                    out.push(after[1..1 + end].to_owned());
                    rest = &after[1 + end + 1..];
                    continue;
                }
            }
        }
        break;
    }
    out
}

fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let mut search = 0usize;
    while let Some(found) = text[search..].find(marker) {
        let pos = search + found + marker.len();
        let mut rest = text[pos..].trim_start();
        if marker.is_empty() {
            rest = rest.trim_start_matches(|c: char| c != '"' && c != '\'');
        } else if marker == "new_usertype<" || marker == "new_enum<" || marker == ".set(" {
            rest = rest.trim_start_matches(|c: char| c != '"' && c != '\'');
        }
        if let Some(quote) = rest.chars().next() {
            if quote == '"' || quote == '\'' {
                if let Some(end) = rest[1..].find(quote) {
                    return Some(rest[1..1 + end].to_owned());
                }
            }
        }
        if pos <= search { break; }
        search = pos;
    }
    None
}

fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    for (i, c) in text.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' if depth > 0 => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[start..i].trim().to_owned());
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < text.len() {
        out.push(text[start..].trim().to_owned());
    }
    out
}

/// Strip C++ comments and strings only enough to find code structure.
fn code_lines(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut block_comment = false;
    for raw in source.lines() {
        if block_comment {
            if raw.contains("*/") {
                block_comment = false;
            }
            out.push(raw.to_owned());
            continue;
        }
        let mut in_string: Option<char> = None;
        let mut cut = raw.len();
        let bytes = raw.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if let Some(q) = in_string {
                if c == '\\' {
                    i += 2;
                    continue;
                }
                if c == q {
                    in_string = None;
                }
            } else if c == '"' || c == '\'' {
                in_string = Some(c);
            } else if c == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                out.push(raw.to_owned());
                block_comment = !raw[i + 2..].contains("*/");
                cut = i;
                break;
            } else if c == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                // Keep the comment text so /// metadata can be parsed; strip
                // only the marker in parse_source.
                out.push(raw.to_owned());
                i = bytes.len();
                break;
            }
            i += 1;
        }
        if i < bytes.len() {
            // comment was pushed above
            continue;
        }
        out.push(raw[..cut].to_owned());
    }
    out
}

/// Discover source files and include roots from CLI inputs.
pub fn discover_cpp_files_with(
    paths: &[std::path::PathBuf],
    include_dirs: &[std::path::PathBuf],
    filter: &crate::pattern::PathFilter,
) -> Result<(Vec<std::path::PathBuf>, Vec<std::path::PathBuf>)> {
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    for path in paths {
        if path.is_dir() {
            collect_cpp_files(path, &mut files, filter)?;
        } else if filter.allows(path) {
            files.push(path.clone());
        }
    }
    // Follow quoted #include directives so the user only has to pass .cpp
    // entry points: headers and helper translation units are discovered.
    let mut queue: Vec<std::path::PathBuf> = files.clone();
    let mut seen = std::collections::BTreeSet::new();
    let mut roots: Vec<std::path::PathBuf> = files.iter()
        .filter_map(|p| p.parent().map(|d| d.to_path_buf()))
        .collect();
    roots.extend(include_dirs.iter().cloned());
    // Collect include directories from CMakeLists.txt files near the inputs.
    for root in roots.clone() {
        if let Some(project) = root.ancestors().nth(2).or_else(|| root.ancestors().last()) {
            let mut cmake_dirs = Vec::new();
            find_cmake(project, &mut cmake_dirs, 3);
            for cmake in cmake_dirs {
                let Ok(text) = std::fs::read_to_string(&cmake) else { continue; };
                let base = cmake.parent().unwrap_or(project);
                for dir in cmake_include_dirs(&text) {
                    let mut resolved = base.join(dir.replace("${CMAKE_CURRENT_SOURCE_DIR}", "."));
                    if let Ok(canon) = std::fs::canonicalize(&resolved) { resolved = canon; }
                    if resolved.is_dir() { roots.push(resolved); }
                }
            }
        }
    }
    // clangd/compile_commands.json is the most reliable source of include paths.
    for path in paths {
        for ancestor in path.ancestors() {
            let candidates = [
                ancestor.join("compile_commands.json"),
                ancestor.join("build/compile_commands.json"),
            ];
            for cc in candidates {
                if !cc.is_file() { continue; }
                let Ok(text) = std::fs::read_to_string(&cc) else { continue; };
                if let Ok(entries) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(items) = entries.as_array() {
                        for item in items {
                            let command_owned = item.get("arguments").and_then(|v| v.as_array())
                                .map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "));
                            let Some(command) = item.get("command").and_then(|v| v.as_str())
                                .or(command_owned.as_deref())
                            else { continue; };
                            let dir = item.get("directory").and_then(|v| v.as_str()).unwrap_or(".");
                            let base = std::path::Path::new(dir);
                            let mut tokens = command.split_whitespace().peekable();
                            while let Some(tok) = tokens.next() {
                                if tok == "-I" {
                                    if let Some(inc) = tokens.next() { roots.push(base.join(inc)); }
                                } else if let Some(inc) = tok.strip_prefix("-I") {
                                    roots.push(base.join(inc));
                                } else if tok == "-isystem" {
                                    if let Some(inc) = tokens.next() { roots.push(base.join(inc)); }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    while let Some(file) = queue.pop() {
        let key = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
        if !seen.insert(key.clone()) { continue; }
        let Ok(text) = std::fs::read_to_string(&file) else { continue; };
        for inc in quoted_includes(&text) {
            let mut candidates = Vec::new();
            if let Some(parent) = file.parent() { candidates.push(parent.join(&inc)); }
            for root in &roots { candidates.push(root.join(&inc)); }
            // Also search the common source tree by basename (handles
            // `src/host.cpp` including `include/helpers.hpp`).
            let base = std::path::Path::new(&inc);
            for root in &roots {
                if let Some(grand) = root.parent() {
                    let mut found = Vec::new();
                    search_basename(grand, base.file_name().and_then(|n| n.to_str()).unwrap_or(""), &mut found, 3);
                    candidates.extend(found);
                }
            }
            for cand in candidates {
                if cand.is_file() && !seen.contains(&std::fs::canonicalize(&cand).unwrap_or_else(|_| cand.clone())) {
                    if !files.contains(&cand) { files.push(cand.clone()); }
                    queue.push(cand.clone());
                    // Headers usually declare functions implemented in a sibling
                    // .cpp with the same stem (helpers.hpp -> helpers.cpp).
                    if let Some(stem) = cand.file_stem().and_then(|s| s.to_str()) {
                        if let Some(parent) = cand.parent() {
                            for ext in ["cpp", "cc", "cxx"] {
                                let sibling = parent.join(format!("{}.{}", stem, ext));
                                if sibling.is_file() && !files.contains(&sibling) {
                                    files.push(sibling.clone());
                                    queue.push(sibling);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // `exclude` also drops files that were pulled in through `#include`.
    files.retain(|f| filter.allows_transitive(f));
    files.sort();
    files.dedup();
    // The same header is reachable as `include/x.hpp`, `./include/x.hpp` and
    // through an absolute include root. Collapse those spellings so the
    // provenance header lists each file once.
    let mut unique: Vec<std::path::PathBuf> = Vec::with_capacity(files.len());
    let mut keys = std::collections::BTreeSet::new();
    for file in files {
        let key = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
        if keys.insert(key) {
            unique.push(file);
        }
    }
    // Include roots are reported verbatim; drop repeats and keep the order.
    let mut seen_roots = std::collections::BTreeSet::new();
    roots.retain(|root| seen_roots.insert(root.clone()));
    Ok((unique, roots))
}

/// Parse one or more C++ files (or directories) with extra CLI options.
pub fn parse_cpp_files_with(
    paths: &[std::path::PathBuf],
    include_dirs: &[std::path::PathBuf],
    filter: &crate::pattern::PathFilter,
) -> Result<Api> {
    parse_cpp_files_detailed(paths, include_dirs, filter).map(|(api, _)| api)
}

/// Parse the inputs and also report which files were actually read.
///
/// The file list feeds the provenance header of the generated stub, so it is
/// returned in the same order the parser consumed it.
pub fn parse_cpp_files_detailed(
    paths: &[std::path::PathBuf],
    include_dirs: &[std::path::PathBuf],
    filter: &crate::pattern::PathFilter,
) -> Result<(Api, Vec<std::path::PathBuf>)> {
    let (files, _) = discover_cpp_files_with(paths, include_dirs, filter)?;
    let mut combined = String::new();
    for file in &files {
        let text = std::fs::read_to_string(file)
            .with_context(|| format!("reading {}", file.display()))?;
        combined.push_str("// --- solstub source boundary ---\n");
        combined.push_str(&text);
        if !combined.ends_with('\n') { combined.push('\n'); }
    }
    Ok((parse_source(&combined)?, files))
}

#[allow(dead_code)]
pub fn parse_cpp_files(paths: &[std::path::PathBuf]) -> Result<Api> {
    parse_cpp_files_with(paths, &[], &crate::pattern::PathFilter::keep_all())
}

fn search_basename(dir: &std::path::Path, name: &str, out: &mut Vec<std::path::PathBuf>, depth: usize) {
    if depth == 0 { return; }
    let Ok(entries) = std::fs::read_dir(dir) else { return; };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() { search_basename(&p, name, out, depth - 1); }
        else if p.file_name().and_then(|n| n.to_str()) == Some(name) { out.push(p); }
    }
}

fn find_cmake(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>, depth: usize) {
    if depth == 0 { return; }
    let Ok(entries) = std::fs::read_dir(dir) else { return; };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().and_then(|n| n.to_str()) == Some("build") { continue; }
            find_cmake(&p, out, depth - 1);
        } else if p.file_name().and_then(|n| n.to_str()) == Some("CMakeLists.txt") {
            out.push(p);
        }
    }
}

fn cmake_include_dirs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') { continue; }
        if line.contains("include_directories") || line.contains("target_include_directories") {
            for token in line.split(|c: char| c == '(' || c == ')' || c.is_whitespace()) {
                if token.starts_with("${") || token.starts_with('/') || token.contains('/') || token.starts_with(".") {
                    let clean = token.trim_matches(|c: char| c == '"' || c == '\'');
                    if !clean.is_empty() && !clean.starts_with("${CMAKE_CURRENT_SOURCE_DIR}/src") {
                        out.push(clean.to_owned());
                    }
                }
            }
        }
    }
    out
}

fn quoted_includes(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("#include") {
            let rest = rest.trim();
            if rest.starts_with('"') {
                if let Some(end) = rest[1..].find('"') {
                    out.push(rest[1..1 + end].to_owned());
                }
            }
        }
    }
    out
}

fn collect_cpp_files(
    dir: &std::path::Path,
    out: &mut Vec<std::path::PathBuf>,
    filter: &crate::pattern::PathFilter,
) -> Result<()> {
    let exts = ["hpp", "hxx", "hh", "h", "cpp", "cc", "cxx"];
    for entry in std::fs::read_dir(dir)
        .with_context(|| format!("reading directory {}", dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            if !filter.skips_dir(&path) {
                collect_cpp_files(&path, out, filter)?;
            }
        } else if path.extension().and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e))
            && filter.allows(&path)
        {
            out.push(path);
        }
    }
    Ok(())
}

fn replace_word(text: &str, word: &str, replacement: &str) -> String {
    if word.is_empty() { return text.to_owned(); }
    let bytes = text.as_bytes();
    let wb = word.as_bytes();
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        if i + wb.len() <= bytes.len() && &bytes[i..i + wb.len()] == wb
            && (i == 0 || !is_word(bytes[i - 1]))
            && (i + wb.len() == bytes.len() || !is_word(bytes[i + wb.len()])) {
            out.push_str(replacement);
            i += wb.len();
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn balanced_call_body(text: &str, marker: &str) -> Option<String> {
    let start = text.find(marker)? + marker.len();
    let open = text[start..].find('(')? + start;
    let mut depth = 0i32;
    let bytes = text.as_bytes();
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 { return Some(text[open + 1..i].to_owned()); }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Expand simple object-like function macros used by C++ hosts to register
/// Lua API, e.g. `#define ADD_ENUM(x) lua[#x] = x` followed by `ADD_ENUM(FOO)`.
fn expand_registration_macros(source: &str) -> String {
    let raw: Vec<&str> = source.lines().collect();
    let mut defs: std::collections::HashMap<String, (String, String)> =
        std::collections::HashMap::new();
    let mut i = 0;
    while i < raw.len() {
        let t = raw[i].trim_start();
        if let Some(rest) = t.strip_prefix("#define ") {
            let rest = rest.trim();
            if let Some(pos) = rest.find('(') {
                if pos > 0 && rest[pos + 1..].starts_with(|c: char| c.is_alphabetic() || c == '_')
                    && rest.as_bytes().get(pos + 1..).is_some_and(|_| rest.contains(')')) {
                    let name = rest[..pos].trim().to_owned();
                    let param = rest[pos + 1..].split(')').next().unwrap_or("").trim().to_owned();
                    let mut body = rest.split_once(')').map(|(_, b)| b.trim().to_owned()).unwrap_or_default();
                    let mut j = i + 1;
                    while body.ends_with('\\') && j < raw.len() {
                        body.pop();
                        body.push(' ');
                        body.push_str(raw[j].trim());
                        j += 1;
                    }
                    defs.insert(name, (param, body));
                }
            }
        }
        i += 1;
    }
    raw.into_iter().map(|line| {
        let mut out = line.to_owned();
        for (name, (param, body)) in &defs {
            let prefix = format!("{}(", name);
            let mut search = 0;
            while let Some(pos) = out[search..].find(&prefix) {
                let start = search + pos;
                let arg_start = start + prefix.len();
                let Some(arg_end) = out[arg_start..].find(')') else { break; };
                let arg = out[arg_start..arg_start + arg_end].trim().to_owned();
                let mut expanded = body.clone();
                let placeholder = "\u{1}";
                expanded = expanded.replace(&format!("#{}", param), placeholder);
                expanded = replace_word(&expanded, param, &arg);
                expanded = expanded.replace(placeholder, &format!("\"{}\"", arg));
                out.replace_range(start..arg_start + arg_end + 1, &expanded);
                search = start + expanded.len();
            }
        }
        out
    }).collect::<Vec<_>>().join("\n")
}

pub fn parse_source(source: &str) -> Result<Api> {
    let expanded = expand_registration_macros(source);
    let lines = code_lines(&expanded);
    let ast = crate::ts_ast::AstDb::parse(&expanded);
    let mut api = Api { module: source_module(path_stub()), ..Api::default() };
    let mut pending = PendingComments::default();
    let mut current_type: Option<String> = None;
    let mut usertype_vars: std::collections::HashMap<String, (String, String)> = std::collections::HashMap::new();
    let mut fun_meta: BTreeMap<String, FunMeta> = BTreeMap::new();
    let mut function_docs: BTreeMap<String, FunMeta> = BTreeMap::new();
    let mut table_functions: Vec<(String, String)> = Vec::new();
    let mut explicit_overloads: Vec<Function> = Vec::new();
    let mut constants: Vec<Constant> = Vec::new();
    let mut member_meta: std::collections::HashMap<String, Vec<String>> = std::collections::HashMap::new();

    let mut block_comment = false;
    for (idx, line) in lines.iter().enumerate() {
        let mut effective = line.trim().to_owned();
        if effective.contains('[') && !effective.contains('=') && idx + 1 < lines.len()
            && lines[idx + 1].trim_start().starts_with('=') {
            effective.push(' ');
            effective.push_str(lines[idx + 1].trim());
        }
        let trimmed = effective.as_str();
        if trimmed.contains("solstub source boundary") {
            pending = PendingComments::default();
            continue;
        }
        if block_comment {
            if trimmed.contains("*/") {
                let before = trimmed.split("*/").next().unwrap_or("").trim();
                if !before.is_empty() { pending.lines.push(before.to_owned()); }
                block_comment = false;
            } else if !trimmed.is_empty() {
                pending.lines.push(trimmed.trim_start_matches('*').trim().to_owned());
            }
            continue;
        }
        if trimmed.starts_with("/*") {
            let after = trimmed.trim_start_matches("/*").trim();
            if let Some(end) = after.find("*/") {
                let text = after[..end].trim();
                if !text.is_empty() { pending.lines.push(text.to_owned()); }
            } else {
                if !after.is_empty() { pending.lines.push(after.trim_start_matches('*').trim().to_owned()); }
                block_comment = true;
            }
            continue;
        }
        if let Some(doc) = line_doc(trimmed) {
            if pending.lines.last() != Some(&doc) { pending.lines.push(doc); }
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        // A doc comment directly above a C++ function definition is attached
        // to that function and used when the function is registered later.
        if !pending.lines.is_empty() {
            if let Some((name, sig)) = declared_function(source, trimmed) {
                let meta = FunMeta::from_lines(&pending.lines);
                let name = name.split("::").last().unwrap_or(&name).to_owned();
                let _ = sig;
                function_docs.entry(name).or_insert(meta);
            }
        }
        if let Some(name) = quoted_after(trimmed, "set_function(") {
            let mut doc_backup = pending.clone();
            let mut meta = pending.take_fun(&name);
            if let Some(from_decl) = function_docs.get(&name).cloned() {
                if meta.doc.is_empty() { meta.doc = from_decl.doc.clone(); }
                if meta.params.iter().all(|p| p.ty == "any") { meta.params = from_decl.params.clone(); }
                if meta.result == "any" { meta.result = from_decl.result.clone(); }
                for s in from_decl.see {
                    if !meta.see.contains(&s) { meta.see.push(s); }
                }
            }
            let mut block = trimmed.to_owned();
            let mut j = idx + 1;
            while !block_closed(&block) && j < lines.len() {
                block.push(' ');
                block.push_str(lines[j].trim());
                j += 1;
            }
            let arg_text = block.split_once("set_function(").map(|(_, r)| r).unwrap_or("");
            let owner = trimmed.split("set_function(").next().unwrap_or("").trim();
            let owner_base = owner.trim_end_matches('.').rsplit('.').next().unwrap_or(owner).trim();
            if owner.contains('.') && owner_base != "lua" && owner_base != "state" && owner_base != "sol" {
                let mut meta = pending.take_fun(&name);
                if let Some(sig) = crate::cpp_signature::lambda_signature(arg_text)
                    .or_else(|| crate::cpp_signature::free_function(source, &name))
                    .or_else(|| ast.functions.get(&name).cloned()) {
                    apply_fun_signature(&mut meta, &sig);
                }
                let table_name = format!("{}.{}", owner.trim_end_matches('.'), name);
                table_functions.push((table_name.clone(), String::new()));
                fun_meta.insert(table_name, meta);
                pending = PendingComments::default();
                continue;
            }
            let mut sigs = crate::cpp_signature::lambda_signatures(arg_text);
            if sigs.is_empty() {
                for fname in crate::cpp_signature::overload_function_names(arg_text) {
                    if let Some(sig) = crate::cpp_signature::free_function(source, &fname)
                        .or_else(|| ast.functions.get(&fname).cloned()) {
                        sigs.push(sig);
                    }
                }
            }
            let sigs = if sigs.is_empty() {
                let member_ptr = arg_text.rsplit_once("&").and_then(|(_, rest)| {
                    let rest = rest.trim().trim_end_matches(|c: char| !(c.is_alphanumeric() || c == '_'));
                    rest.split_once("::").map(|(class, member)| {
                        let class = class.trim().rsplit("::").next().unwrap_or(class).trim().to_owned();
                        let member = crate::cpp_signature::clean_member(member);
                        crate::cpp_signature::class_member(source, &class, member)
                            .or_else(|| ast.class_member(&class, member).map(|s| {
                                (s.result, !s.params.is_empty(), s.params)
                            }))
                            .map(|(result, _, params)| {
                                let mut all = vec![("self".to_owned(), class.clone())];
                                all.extend(params);
                                crate::cpp_signature::Signature { params: all, result }
                            })
                    }).flatten()
                });
                member_ptr.into_iter().collect::<Vec<_>>()
            } else { sigs };
            let sigs = if sigs.is_empty() {
                crate::cpp_signature::free_function(source, &name)
                    .or_else(|| ast.functions.get(&name).cloned())
                    .into_iter().collect()
            } else { sigs };
            let mut resolved_sigs = Vec::new();
            for sig in &sigs {
                resolved_sigs.push(crate::cpp_signature::Signature {
                    params: sig.params.iter().map(|(n, t)| (n.clone(), ast.resolve_alias(t))).collect(),
                    result: ast.resolve_alias(&sig.result),
                });
            }
            if let Some(first) = resolved_sigs.first() {
                apply_fun_signature(&mut meta, first);
                for extra in resolved_sigs.iter().skip(1) {
                    let mut extra_meta = doc_backup.take_fun(&name);
                    apply_fun_signature(&mut extra_meta, extra);
                    explicit_overloads.push(Function {
                        name: name.clone(),
                        params: extra_meta.params,
                        result: extra_meta.result,
                        doc: extra_meta.doc,
                        method: false, see: extra_meta.see,
                    });
                }
            }
            fun_meta.insert(name.clone(), meta);
            api.functions.push(Function {
                name,
                params: Vec::new(),
                result: "any".into(),
                doc: String::new(),
                method: false, see: Vec::new(),
            });
            pending = PendingComments::default();
            continue;
        }
        if trimmed.contains("new_enum<") && trimmed.contains('(') {
            let name = quoted_after(trimmed, "new_enum<")
                .unwrap_or_else(|| "Enum".to_owned());
            let mut block = trimmed.to_owned();
            let mut j = idx + 1;
            while !block_closed(&block) && j < lines.len() {
                block.push(' ');
                block.push_str(lines[j].trim());
                j += 1;
            }
            let args_text = block.split_once('(').map(|(_, r)| r).unwrap_or("");
            let args = split_args(args_text.trim_end_matches(')'));
            let mut expect_key: Option<String> = None;
            let mut seen_name = false;
            let mut index = 0i64;
            let cpp_enum = trimmed.split_once("new_enum<")
                .and_then(|(_, r)| r.find('>').map(|i| &r[..i])).unwrap_or(&name)
                .rsplit("::").next().unwrap_or(&name).trim().to_owned();
            let enum_vals = crate::cpp_signature::enum_values(source, &cpp_enum);
            for arg in args {
                let arg = arg.trim();
                if expect_key.is_none() {
                    if !seen_name && quoted_after(arg, "").is_some() {
                        seen_name = true;
                    } else if let Some(k) = quoted_after(arg, "") {
                        expect_key = Some(k);
                    }
                } else if let Some(key) = expect_key.take() {
                    constants.push(Constant {
                        name: format!("{}.{}", name, key),
                        ty: "int".to_owned(),
                        value: if let Some(v) = enum_vals.get(&key).cloned() {
                            v
                        } else {
                            let v = index.to_string();
                            index += 1;
                            v
                        },
                        doc: String::new(),
                    });
                }
            }
            pending = PendingComments::default();
            continue;
        }
        if (trimmed.contains("new_usertype<") || trimmed.contains("new_usertype("))
            && trimmed.contains('(') {
            let name = quoted_after(trimmed, "new_usertype<")
                .or_else(|| quoted_after(trimmed, "new_usertype("))
                .unwrap_or_else(|| "Type".to_owned());
            let cpp_type = trimmed.split_once("new_usertype<")
                .and_then(|(_, r)| r.find('>').map(|i| &r[..i]))
                .unwrap_or(&name).trim().to_owned();
            let var_from_lhs = trimmed.split_once('=').map(|(lhs, _)| {
                lhs.split_whitespace().last().unwrap_or("").trim().to_owned()
            });
            let var = var_from_lhs.filter(|v| !v.is_empty() && v != "auto")
                .or_else(|| {
                    lines[..idx].iter().rev().take(4).find_map(|prev| {
                        let p = prev.trim();
                        if !p.contains('=') && (p.starts_with("auto ")
                            || p.contains("usertype<")) {
                            let v = p.split_whitespace().last().unwrap_or("").trim()
                                .trim_end_matches(|c: char| !(c.is_alphanumeric() || c == '_'));
                            if !v.is_empty() && v != "auto" { Some(v.to_owned()) } else { None }
                        } else { None }
                    })
                });
            if let Some(var) = var {
                usertype_vars.insert(var, (name.clone(), cpp_type.clone()));
            }
            let meta = pending.take_field(&name, "any");
            let mut type_doc_lines: Vec<String> = Vec::new();
            for line in meta.doc.lines() {
                if !type_doc_lines.iter().any(|l| l == line) { type_doc_lines.push(line.to_owned()); }
            }
            let mut type_def = TypeDef {
                name: name.clone(),
                doc: type_doc_lines.join("\n"),
                ..TypeDef::default()
            };
            current_type = Some(name.clone());
            // Parse trailing arguments on the same line and following lines.
            let mut block = trimmed.to_owned();
            let mut j = idx + 1;
            let mut member_comments: Vec<String> = Vec::new();
            let mut in_block_comment = false;
            while !block_closed(&block) && j < lines.len() {
                let part = lines[j].trim();
                if in_block_comment {
                    if part.contains("*/") { in_block_comment = false; }
                    j += 1;
                    continue;
                }
                if part.starts_with("/*") {
                    if !part.contains("*/") { in_block_comment = true; }
                    j += 1;
                    continue;
                }
                if part.starts_with("///") {
                    if let Some(doc) = line_doc(part) { member_comments.push(doc); }
                } else if part.starts_with('"') {
                    let key = quoted_after(part, "").unwrap_or_default();
                    if !key.is_empty() && !member_comments.is_empty() {
                        member_meta.insert(key, member_comments.drain(..).collect());
                    } else {
                        member_comments.clear();
                    }
                }
                block.push(' ');
                block.push_str(part);
                j += 1;
            }
            member_comments.clear();
            let args_text = block.split_once('(').map(|(_, s)| s).unwrap_or("");
            if let Some(factories) = balanced_call_body(&block, "sol::factories") {
                for sig in crate::cpp_signature::lambda_signatures(&factories) {
                    let params = sig.params.iter().map(|(_, t)| crate::types::map_cpp(t).render())
                        .collect::<Vec<_>>().join(", ");
                    type_def.call_operators.push(format!("call({}): {}", params,
                        crate::types::safe_annotation_name(&name)));
                }
            }
            if let Some(pos) = block.find("sol::bases<") {
                let after = &block[pos + "sol::bases<".len()..];
                if let Some(end) = after.find('>') {
                    for base in split_args(&after[..end]) {
                        let base = base.trim().trim_start_matches("public ")
                            .trim_start_matches("private ").trim().to_owned();
                        if !base.is_empty() { type_def.bases.push(base); }
                    }
                }
            }
            if let Some(ctor_pos) = block.find("sol::constructors<") {
                let after = &block[ctor_pos + "sol::constructors<".len()..];
                if let Some(end) = after.find(">") {
                    for ctor in split_args(&after[..end]) {
                        let ctor = ctor.trim();
                        let inner = ctor.strip_prefix(&format!("{}(", cpp_type.rsplit("::").next().unwrap_or(&cpp_type)))
                            .or_else(|| ctor.find('(').map(|i| &ctor[i + 1..]))
                            .unwrap_or("")
                            .trim_end_matches(')');
                        let params = crate::cpp_signature::parse_params(inner)
                            .into_iter().map(|(n, t)| Param {
                                name: n, ty: ast.resolve_alias(&t), optional: false,
                            }).collect();
                        api.functions.push(Function {
                            name: format!("{}.new", name),
                            params,
                            result: name.clone(),
                            doc: String::new(),
                            method: false,
                        see: Vec::new(),
                        });
                    }
                }
            }
            let args = split_args(args_text.trim_end_matches(')'));
            let mut expect_key: Option<String> = None;
            let mut seen_name = false;
            for arg in args {
                let arg = arg.trim();
                if expect_key.is_none() {
                    if !seen_name && quoted_after(arg, "").is_some() {
                        seen_name = true;
                    } else if let Some(k) = quoted_after(arg, "") {
                        expect_key = Some(k);
                    }
                } else {
                    let key = expect_key.take().unwrap();
                    let full = format!("{}.{}", name, key);
                    let template_arg = cpp_type.split_once('<').and_then(|(_, r)| r.trim_end_matches('>').split(',').next())
                        .map(|s| s.trim().to_owned());
                    let subst = |t: String| {
                        if t == "T" {
                            template_arg.clone().unwrap_or(t)
                        } else {
                            t.replace("<T>", &template_arg.clone().map(|a| format!("<{}>", a)).unwrap_or_else(|| "<T>".into()))
                        }
                    };
                    let member_hint = arg.rsplit_once("::")
                        .map(|(_, m)| crate::cpp_signature::clean_member(m));
                    let default_lookup = cpp_type.rsplit("::").next().unwrap_or(&cpp_type).trim().to_owned();
                    let lookup_type = arg.rsplit_once("::")
                        .map(|(owner, _)| owner.rsplit('&').next().unwrap_or(owner)
                            .trim().trim_end_matches(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))
                            .rsplit("::").next().unwrap_or("").trim().to_owned())
                        .filter(|c| !c.is_empty()
                            && c.chars().all(|ch| ch.is_alphanumeric() || ch == '_'))
                        .unwrap_or(default_lookup);
                    let inferred = member_hint.and_then(|m| {
                        crate::cpp_signature::class_member(source, &lookup_type, m)
                            .or_else(|| ast.class_member(&lookup_type, m)
                                .map(|s| (s.result, !s.params.is_empty(), s.params)))
                    });
                    if arg.contains("sol::property") || arg.contains("sol::readonly_property") {
                        let readonly = arg.contains("sol::readonly_property");
                        let marker = if readonly { "sol::readonly_property" } else { "sol::property" };
                        let prop_args = arg.split(marker).nth(1).unwrap_or("");
                        let member_names: Vec<String> = prop_args.split("::").skip(1)
                            .map(|part| part.split(',').next().unwrap_or("")
                                .trim_matches(|c: char| !(c.is_alphanumeric() || c == '_'))
                                .to_owned())
                            .filter(|m| !m.is_empty())
                            .collect();
                        let getter = member_names.first().cloned().unwrap_or_default();
                        let ty = crate::cpp_signature::class_member(source, &lookup_type, &getter)
                            .or_else(|| ast.class_member(&lookup_type, &getter)
                                .map(|s| (s.result, !s.params.is_empty(), s.params)))
                            .map(|(t, _, _)| t)
                            .unwrap_or_else(|| "any".to_owned());
                        type_def.fields.push(Field {
                            name: key.clone(),
                            ty: subst(ast.resolve_alias(&ty)),
                            doc: member_meta.remove(&key).unwrap_or_default().join("\n"),
                            read_only: readonly || member_names.len() < 2,
                            is_static: false,
                        });
                        continue;
                    }
                    let lambda_sig = if arg.trim_start().starts_with('[') || arg.contains("[](") {
                        crate::cpp_signature::lambda_signature(arg)
                    } else { None };
                    let is_static = member_hint.map(|m| {
                        source.lines().any(|line| {
                            let l = line.trim();
                            l.contains("static") && crate::cpp_signature::find_word(l, m).is_some()
                        })
                    }).unwrap_or(false);
                    let is_method = lambda_sig.is_some() || inferred.as_ref().map(|(_, m, _)| *m).unwrap_or_else(|| {
                        let member_pointer = arg.contains("&") && arg.contains("::");
                        if !member_pointer {
                            return false;
                        }
                        if arg.contains("(") || arg.contains("function") || arg.contains("lambda")
                            || arg.contains("+") || arg.contains("[]") || arg.contains("{")
                        {
                            return true;
                        }
                        // `&Class::member` without parentheses is ambiguous: it can be a
                        // data member pointer or a member function pointer, and only the
                        // class declaration settles it. When the class is absent from the
                        // parsed source the doc comment is the remaining evidence --
                        // `@param`/`@return` describe a call, so keep the method instead
                        // of degrading it to an untyped field.
                        member_meta.get(&key).is_some_and(|lines| {
                            lines.iter().any(|line| {
                                line.contains("@param") || line.contains("@return")
                            })
                        })
                    });
                    if is_method {
                        let mut fm = if let Some(comments) = member_meta.remove(&key) {
                            FunMeta::from_lines(&comments)
                        } else {
                            fun_meta.get(&full).cloned().unwrap_or_else(|| FunMeta {
                                doc: String::new(),
                                params: vec![Param { name: "arg1".into(), ty: "any".into(), optional: true }],
                                result: "any".into(), see: Vec::new(),
                            })
                        };
                        if let Some(sig) = &lambda_sig {
                            if fm.result == "any" { fm.result = subst(ast.resolve_alias(&sig.result)); }
                            if fm.params.iter().any(|p| p.ty == "any") {
                                fm.params = sig.params.iter().map(|(n, t)| Param {
                                    name: n.clone(), ty: subst(ast.resolve_alias(t)), optional: false,
                                }).collect();
                                if fm.params.first().map(|p| p.ty == name).unwrap_or(false) {
                                    fm.params.remove(0);
                                }
                            }
                        } else if let Some((ret, _, params)) = inferred {
                            if fm.result == "any" { fm.result = subst(ret); }
                            if fm.params.iter().any(|p| p.ty == "any") {
                                fm.params = params.into_iter().map(|(n, t)| Param {
                                    name: n, ty: subst(t), optional: false,
                                }).collect();
                            }
                        }
                        if is_static {
                            api.functions.push(Function {
                                name: format!("{}.{}", name, key),
                                params: fm.params,
                                result: fm.result,
                                doc: fm.doc,
                                method: false, see: fm.see.clone(),
                            });
                        } else {
                            type_def.methods.push(Function {
                                name: key,
                                params: fm.params,
                                result: fm.result,
                                doc: fm.doc,
                                method: true, see: fm.see.clone(),
                            });
                        }
                    } else {
                        let inferred_ty = arg.rsplit_once("::")
                            .map(|(_, m)| crate::cpp_signature::clean_member(m))
                            .and_then(|m| {
                                crate::cpp_signature::class_member(source, &lookup_type, m)
                                    .or_else(|| ast.class_member(&lookup_type, m).map(|s| (s.result, !s.params.is_empty(), s.params)))
                                    .map(|(t, _, _)| subst(ast.resolve_alias(&t)))
                            })
                            .unwrap_or_else(|| "any".into());
                        let fm = if let Some(comments) = member_meta.remove(&key) {
                            let mut m = FieldMeta::from_lines(&comments, &key, &inferred_ty);
                            if m.ty == "any" { m.ty = inferred_ty; }
                            m
                        } else {
                            FieldMeta { doc: String::new(), ty: inferred_ty, read_only: false }
                        };
                        type_def.fields.push(Field {
                            name: key,
                            ty: fm.ty,
                            read_only: fm.read_only,
                            doc: fm.doc,
                            ..Field::default()
                        });
                    }
                }
            }
            api.types.push(type_def);
            pending = PendingComments::default();
            continue;
        }
        // lua["name"] = sol::overload(...) / lambda — function registration.
        if let Some(eq) = trimmed.find('=') {
            let left = trimmed[..eq].trim();
            let right = trimmed[eq + 1..].trim();
            if left.contains("[\"") && (right.contains("sol::overload") || right.contains('[')) {
                let keys = bracket_keys(left);
                if let Some(name) = keys.first().cloned() {
                    let mut block = right.to_owned();
                    let mut j = idx + 1;
                    while !block_closed(&block) && j < lines.len() {
                        block.push(' ');
                        block.push_str(lines[j].trim());
                        j += 1;
                    }
                    let mut doc_backup = pending.clone();
                    let mut meta = pending.take_fun(&name);
                    let sigs = crate::cpp_signature::lambda_signatures(&block);
                    if let Some(first) = sigs.first() {
                        apply_fun_signature(&mut meta, first);
                        for extra in sigs.iter().skip(1) {
                            let mut em = doc_backup.take_fun(&name);
                            apply_fun_signature(&mut em, extra);
                            explicit_overloads.push(Function {
                                name: name.clone(), params: em.params,
                                result: em.result, doc: em.doc, method: false,
                            see: Vec::new(),
                            });
                        }
                    }
                    fun_meta.insert(name.clone(), meta);
                    api.functions.push(Function {
                        name, params: Vec::new(), result: "any".into(),
                        doc: String::new(), method: false,
                    see: Vec::new(),
                    });
                    pending = PendingComments::default();
                    continue;
                }
            }
        }
        // Assignment-style usertype registration:
        //   auto t = lua.new_usertype<T>("T");
        //   t["name"] = &T::member;
        //   t["prop"] = sol::property(&T::get, &T::set);
        //   t.set("name", sol::readonly(&T::field));
        //   t[sol::base_classes] = sol::bases<Base>();
        let mut assigned: Option<(String, String, String)> = None;
        for (var, (lua_name, _cpp)) in &usertype_vars {
            if let Some(pos) = trimmed.find(&format!("{}[", var)) {
                if let Some(eq) = trimmed[pos..].find('=') {
                    let left = &trimmed[pos..pos + eq];
                    let key = if left.contains("base_classes") {
                        "__bases".to_owned()
                    } else {
                        quoted_after(left, "[").unwrap_or_default()
                    };
                    let rhs = trimmed[pos + eq + 1..].trim().trim_end_matches(';').trim().to_owned();
                    assigned = Some((lua_name.clone(), key, rhs));
                    break;
                }
            }
            if let Some(pos) = trimmed.find(&format!("{}.set(", var)) {
                if let Some(name) = quoted_after(&trimmed[pos..], ".set(") {
                    let after = trimmed[pos..].split_once(".set(").map(|(_, r)| r).unwrap_or("");
                    let rhs = after.rsplit_once(')').map(|(r, _)| r).unwrap_or(after)
                        .trim().trim_end_matches(';').trim();
                    let rhs = rhs.split_once(',').map(|(_, r)| r.trim()).unwrap_or(rhs).to_owned();
                    assigned = Some((lua_name.clone(), name, rhs));
                    break;
                }
            }
        }
        if let Some((lua_name, key, rhs)) = assigned {
            if let Some(td) = api.types.iter_mut().find(|t| t.name == lua_name) {
                if key == "__bases" {
                    if let Some(pos) = rhs.find("sol::bases<") {
                        let after = &rhs[pos + "sol::bases<".len()..];
                        if let Some(end) = after.find('>') {
                            for b in split_args(&after[..end]) {
                                let b = b.trim().trim_start_matches("public ")
                                    .trim_start_matches("private ").to_owned();
                                if !b.is_empty() && !td.bases.contains(&b) { td.bases.push(b); }
                            }
                        }
                    }
                    pending = PendingComments::default();
                    continue;
                }
                let readonly = rhs.contains("readonly");
                let prop = rhs.contains("sol::property") || rhs.contains("sol::readonly_property");
                let mut member_ptrs: Vec<(String, String)> = Vec::new();
                for (pos, _) in rhs.match_indices('&') {
                    let rest = &rhs[pos + 1..];
                    if let Some((class, after)) = rest.split_once("::") {
                        let class = class.trim().trim_start_matches(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .rsplit("::").next().unwrap_or(class).trim().to_owned();
                        let member: String = after.chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                        if !class.is_empty() && !member.is_empty() {
                            member_ptrs.push((class, member));
                        }
                    }
                }
                let (class, member) = member_ptrs.first().cloned()
                    .unwrap_or_else(|| (td.name.clone(), "__unknown".to_owned()));
                let info = if member == "__unknown" { None } else {
                    crate::cpp_signature::class_member(source, &class, &member)
                        .or_else(|| ast.class_member(&class, &member)
                            .map(|s| (s.result, !s.params.is_empty(), s.params)))
                };
                let setter = member_ptrs.get(1).map(|(_, m)| m.as_str());
                let is_method = !prop && info.as_ref().map(|(_, m, _)| *m).unwrap_or(false);
                if is_method {
                    if let Some((result, _, params)) = info {
                        td.methods.push(Function {
                            name: key.clone(),
                            params: std::iter::once(Param {
                                name: "self".into(), ty: td.name.clone(), optional: false,
                            }).chain(params.into_iter().map(|(n, t)| Param {
                                name: n, ty: ast.resolve_alias(&t), optional: false,
                            })).collect(),
                            result: ast.resolve_alias(&result),
                            doc: pending.take_fun(&key).doc,
                            method: true,
                        see: Vec::new(),
                        });
                    }
                } else {
                    let ty = info.map(|(t, _, _)| ast.resolve_alias(&t))
                        .unwrap_or_else(|| "any".to_owned());
                    td.fields.push(Field {
                        name: key.clone(),
                        ty,
                        read_only: readonly || (prop && setter.is_none()),
                        doc: pending.take_field(&key, "any").doc,
                        ..Field::default()
                    });
                }
                pending = PendingComments::default();
                continue;
            }
        }
        // lua["name"] = value; — constant registration (including macro-expanded enums).
        if let Some(eq) = trimmed.find('=') {
            let left = trimmed[..eq].trim();
            let value = trimmed[eq + 1..].trim().trim_end_matches(';').trim();
            if left.contains("[\"") && bracket_keys(left).len() == 1 {
                if let Some(name) = quoted_after(left, "[") {
                    if value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
                        && !value.is_empty() && !value.contains("sol::") {
                        let meta = pending.take_field(&name, &crate::cpp_signature::infer_type(value));
                        constants.push(Constant {
                            name: name.clone(),
                            ty: meta.ty,
                            value: crate::cpp_signature::constant_value(value),
                            doc: meta.doc,
                        });
                        fun_meta.entry(name).or_default();
                        pending = PendingComments::default();
                        continue;
                    }
                }
            }
        }
        // lua.set("name", value) — constant registration.
        if let Some(name) = quoted_after(trimmed, ".set(") {
            let value = trimmed.split_once(".set(").and_then(|(_, r)| r.rsplit_once(','))
                .map(|(_, v)| v.trim().trim_end_matches(';').trim().trim_end_matches(')').trim())
                .unwrap_or("nil");
            if !value.contains("function") && !value.contains("[]") && !value.contains("overload") {
                let meta = pending.take_field(&name, &crate::cpp_signature::infer_type(value));
                constants.push(Constant {
                    name,
                    ty: meta.ty,
                    value: crate::cpp_signature::constant_value(value),
                    doc: meta.doc,
                });
                pending = PendingComments::default();
                continue;
            }
        }
        // table["X"] = value; table may be `state`, `lua`, or a nested sol table.
        if let Some(eq) = trimmed.find('=') {
            let left = trimmed[..eq].trim();
            if left.contains("[\"") || left.contains("[\'") {
                let keys = bracket_keys(left);
                if let Some(name) = keys.first().cloned() {
                    let value = trimmed[eq + 1..].trim().trim_end_matches(';').trim();
                    let full_name = if keys.len() > 1 {
                        keys.join(".")
                    } else {
                        name
                    };
                    let fallback_ty = if value.contains("create_table") {
                        "table".to_owned()
                    } else {
                        guess_type(value)
                    };
                    let meta = pending.take_field(&full_name, &fallback_ty);
                    // A bare `lua.create_table()` is just the container for
                    // later `lua["Table"]["key"]` assignments; emit only the
                    // leaf constants so the generator creates the table once.
                    if !value.contains("create_table") {
                        constants.push(Constant {
                            name: full_name,
                            ty: meta.ty,
                            value: constant_value(value),
                            doc: meta.doc,
                        });
                    }
                    pending = PendingComments::default();
                    continue;
                }
            }
        }
        // Track table.set_function("name", ...) for functions inside tables.
        if trimmed.contains(".set_function(\"") {
            if let Some(name) = quoted_after(trimmed, ".set_function(") {
                let mut meta = pending.take_fun(&name);
                let arg_text = trimmed.split_once(".set_function(").map(|(_, r)| r).unwrap_or("");
                let sig = crate::cpp_signature::lambda_signature(arg_text)
                    .or_else(|| crate::cpp_signature::free_function(source, &name))
                    .or_else(|| ast.functions.get(&name).cloned());
                if let Some(sig) = sig { apply_fun_signature(&mut meta, &sig); }
                let prefix = trimmed.split(".set_function").next().unwrap_or("table").trim();
                table_functions.push((format!("{}.{}", prefix, name), String::new()));
                fun_meta.insert(format!("{}.{}", prefix, name), meta);
                pending = PendingComments::default();
            }
        }
        let _ = &mut current_type;
    }

    // Enrich functions with metadata; preserve insertion order by name.
    for f in &mut api.functions {
        if let Some(meta) = fun_meta.get(&f.name) {
            f.params = meta.params.clone();
            f.result = meta.result.clone();
            f.doc = meta.doc.clone();
            f.see = meta.see.clone();
        }
    }
    let mut extras_by_name: std::collections::BTreeMap<String, Vec<Function>> =
        std::collections::BTreeMap::new();
    for f in explicit_overloads {
        extras_by_name.entry(f.name.clone()).or_default().push(f);
    }
    let mut merged = Vec::new();
    for f in std::mem::take(&mut api.functions) {
        if let Some(extras) = extras_by_name.remove(&f.name) {
            merged.extend(extras);
        }
        merged.push(f);
    }
    api.functions = merged;
    for (name, _) in table_functions {
        let meta = fun_meta.get(&name).cloned().unwrap_or_default();
        api.functions.push(Function {
            name,
            params: meta.params,
            result: if meta.result.is_empty() { "any".into() } else { meta.result },
            doc: meta.doc,
            method: false, see: meta.see,
        });
    }
    api.constants = constants;
    dedupe_api(&mut api);
    Ok(api)
}

fn dedupe_api(api: &mut Api) {
    let mut seen = std::collections::BTreeSet::new();
    api.functions.retain(|f| {
        let key = format!("{}|{}|{}", f.name,
            f.params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(","),
            f.result);
        seen.insert(key)
    });
    let mut by_name: BTreeMap<String, TypeDef> = BTreeMap::new();
    for t in std::mem::take(&mut api.types) {
        let entry = by_name.entry(t.name.clone()).or_insert_with(|| TypeDef {
            name: t.name.clone(), doc: t.doc.clone(), ..TypeDef::default()
        });
        if entry.doc.is_empty() { entry.doc = t.doc.clone(); }
        entry.has_constructor |= t.has_constructor;
        for b in t.bases {
            if !entry.bases.contains(&b) { entry.bases.push(b); }
        }
        for op in t.call_operators {
            if !entry.call_operators.contains(&op) { entry.call_operators.push(op); }
        }
        for c in t.constructors {
            if !entry.constructors.contains(&c) { entry.constructors.push(c); }
        }
        for f in t.fields {
            if !entry.fields.iter().any(|e| e.name == f.name) { entry.fields.push(f); }
        }
        for m in t.methods {
            let key = format!("{}|{}", m.name,
                m.params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(","));
            if !entry.methods.iter().any(|e| format!("{}|{}", e.name,
                e.params.iter().map(|p| p.ty.as_str()).collect::<Vec<_>>().join(",")) == key) {
                entry.methods.push(m);
            }
        }
    }
    api.types = by_name.into_values().collect();
    let mut seen_const = std::collections::BTreeSet::new();
    api.constants.retain(|c| seen_const.insert(c.name.clone()));
}


fn block_closed(text: &str) -> bool {
    let mut paren = 0i32;
    let mut brace = 0i32;
    let mut in_string: Option<char> = None;
    for c in text.chars() {
        if let Some(q) = in_string {
            if c == q {
                in_string = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => in_string = Some(c),
            '(' => paren += 1,
            ')' => paren -= 1,
            '{' => brace += 1,
            '}' => brace -= 1,
            _ => {}
        }
    }
    paren <= 0 && brace <= 0
}

fn guess_type(value: &str) -> String {
    if value.parse::<i64>().is_ok() {
        "int".into()
    } else if value.parse::<f64>().is_ok() {
        "double".into()
    } else if value == "true" || value == "false" {
        "bool".into()
    } else if value.starts_with('"') {
        "std::string".into()
    } else {
        "any".into()
    }
}

fn constant_value(value: &str) -> String {
    let v = value.trim().trim_end_matches(';').trim();
    if v.starts_with('"') && v.ends_with('"') && v.len() >= 2 {
        let inner = &v[1..v.len() - 1];
        return format!("\"{}\"", inner.replace('\\', "\\\\").replace('"', "\\\""));
    }
    if v == "true" || v == "false" || v.parse::<f64>().is_ok() {
        return v.to_owned();
    }
    if v.contains("create_table") {
        return "{}".into();
    }
    "nil".into()
}

fn source_module(_stub: &str) -> String {
    "api".into()
}

fn path_stub() -> &'static str {
    "source"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_sol2_without_runtime_helpers() {
        let src = r#"
        /// Greets a person.
        /// @param name std::string
        /// @return std::string
        state.set_function("greet", [](std::string name) { return name; });
        state["MAX"] = 42;
        /// A counter.
        state.new_usertype<Counter>("Counter",
            /// @type int
            /// @readonly
            "value", &Counter::value,
            "add", &Counter::add);
        "#;
        let api = parse_source(src).unwrap();
        assert_eq!(api.functions[0].name, "greet");
        assert_eq!(api.functions[0].params[0].ty, "std::string");
        assert_eq!(api.functions[0].result, "std::string");
        assert_eq!(api.types[0].name, "Counter");
        assert_eq!(api.types[0].fields[0].ty, "int");
        assert!(api.types[0].fields[0].read_only);
        assert_eq!(api.constants[0].name, "MAX");
    }
}


#[cfg(test)]
mod realistic_tests {
    use super::*;

    #[test]
    fn ignores_non_api_code_and_parses_registration_inside_function() {
        let src = include_str!("../examples/realistic_host.cpp");
        let api = parse_source(src).unwrap();
        let names: Vec<&str> = api.functions.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["log", "clamp"]);
        assert_eq!(api.types.len(), 1);
        assert_eq!(api.types[0].name, "Config");
        assert_eq!(api.types[0].fields.len(), 2);
        assert!(api.types[0].fields.iter().all(|f| !f.read_only));
        let constants: Vec<&str> = api.constants.iter().map(|c| c.name.as_str()).collect();
        assert!(constants.contains(&"VERSION"));
        assert!(constants.contains(&"DEFAULTS.width"));
        assert!(constants.contains(&"DEFAULTS.height"));
    }
}

#[cfg(test)]
mod no_type_comment_tests {
    use super::*;

    #[test]
    fn infers_types_without_annotation_comments() {
        let src = include_str!("../examples/no_type_comments.cpp");
        let api = parse_source(src).unwrap();
        let greet = api.functions.iter().find(|f| f.name == "greet").unwrap();
        assert_eq!(greet.params[0].name, "name");
        assert_eq!(greet.params[0].ty, "std::string");
        assert_eq!(greet.result, "std::string");
        let dbl = api.functions.iter().find(|f| f.name == "double").unwrap();
        assert_eq!(dbl.params[0].ty, "int");
        assert_eq!(dbl.result, "int");
        let counter = api.types.iter().find(|t| t.name == "Counter").unwrap();
        assert_eq!(counter.fields[0].ty, "int");
        assert_eq!(counter.methods[0].params[0].name, "n");
        assert_eq!(counter.methods[0].params[0].ty, "int");
    }
}

#[cfg(test)]
mod multi_file_tests {
    use super::*;

    #[test]
    fn resolves_types_across_files() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("examples/multi_file");
        let inputs = vec![base.clone()];
        let api = parse_cpp_files(&inputs).unwrap();
        let widget = api.types.iter().find(|t| t.name == "Widget").unwrap();
        assert_eq!(widget.fields[0].ty, "std::string");
        assert_eq!(widget.fields[1].ty, "int");
        let describe = api.functions.iter().find(|f| f.name == "describe_widget").unwrap();
        assert_eq!(describe.params[0].ty, "Widget");
        assert_eq!(describe.result, "std::string");
        let make = api.functions.iter().find(|f| f.name == "make_widget").unwrap();
        assert_eq!(make.result, "Widget");
    }
}

#[cfg(test)]
mod include_discovery_tests {
    use super::*;

    #[test]
    fn follows_includes_from_cpp_entry_point() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("examples/multi_file/src/host.cpp");
        let api = parse_cpp_files(&[base]).unwrap();
        let widget = api.types.iter().find(|t| t.name == "Widget").unwrap();
        assert_eq!(widget.fields[0].ty, "std::string");
        let describe = api.functions.iter().find(|f| f.name == "describe_widget").unwrap();
        assert_eq!(describe.params[0].ty, "Widget");
        assert_eq!(describe.result, "std::string");
    }
}

#[cfg(test)]
mod compile_commands_template_tests {
    use super::*;

    #[test]
    fn compile_commands_include_and_templates() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("examples/cmake_probe/src/host.cpp");
        let api = parse_cpp_files(&[base]).unwrap();
        let mem = api.types.iter().find(|t| t.name == "MemInt").unwrap();
        assert_eq!(mem.fields[0].ty, "int");
        assert_eq!(mem.methods[0].params[0].ty, "int");
        let kind = api.functions.iter().find(|f| f.name == "MemInt.kind").unwrap();
        assert_eq!(kind.result, "std::string");
        assert!(!kind.method);
    }
}

#[cfg(test)]
mod tree_sitter_integration_tests {
    use super::*;

    #[test]
    fn typedef_alias_overload_and_dedupe() {
        let src = include_str!("../examples/ts_probe/sample.cpp");
        let api = parse_source(src).unwrap();
        let over: Vec<_> = api.functions.iter().filter(|f| f.name == "over").collect();
        assert_eq!(over.len(), 2);
        let greet = api.functions.iter().find(|f| f.name == "greet").unwrap();
        assert_eq!(greet.params[0].ty, "std::string");

        let dedup = include_str!("../examples/ts_probe/dedupe.cpp");
        let api = parse_source(dedup).unwrap();
        assert_eq!(api.functions.iter().filter(|f| f.name == "twice").count(), 1);
        assert_eq!(api.types.iter().filter(|t| t.name == "Box").count(), 1);
        assert_eq!(api.types[0].fields[0].ty, "int");
    }
}

#[cfg(test)]
mod namespace_overload_tests {
    use super::*;

    #[test]
    fn namespaced_members_aliases_and_assignment_overloads() {
        let src = include_str!("../examples/ts_probe/namespace.cpp");
        let api = parse_source(src).unwrap();
        let item = api.types.iter().find(|t| t.name == "Item").unwrap();
        assert_eq!(item.fields[0].ty, "unsigned long");
        assert_eq!(item.fields[1].ty, "std::string");
        let calc: Vec<_> = api.functions.iter().filter(|f| f.name == "calc").collect();
        assert_eq!(calc.len(), 2);
        assert_eq!(calc.last().unwrap().params[0].ty, "int");
        let calc2: Vec<_> = api.functions.iter().filter(|f| f.name == "calc2").collect();
        assert_eq!(calc2.len(), 2);
        assert_eq!(calc2.last().unwrap().params[0].ty, "int");
    }
}

#[cfg(test)]
mod enum_and_lambda_tests {
    use super::*;

    #[test]
    fn enum_lambda_member_and_multi_declarator_fields() {
        let src = include_str!("../examples/ts_probe/enum_and_lambda.cpp");
        let api = parse_source(src).unwrap();
        let vec = api.types.iter().find(|t| t.name == "Vec3").unwrap();
        assert_eq!(vec.fields.len(), 3);
        assert!(vec.fields.iter().all(|f| f.ty == "double"));
        let len = vec.methods.iter().find(|f| f.name == "len").unwrap();
        assert_eq!(len.result, "double");
        assert_eq!(len.params.len(), 0);
        let fast = api.constants.iter().find(|c| c.name == "Mode.Fast").unwrap();
        assert_eq!(fast.value, "1");
        let slow = api.constants.iter().find(|c| c.name == "Mode.Slow").unwrap();
        assert_eq!(slow.value, "10");
    }
}

#[cfg(test)]
mod registration_variants_tests {
    use super::*;

    #[test]
    fn sets_function_overloads_constructors_and_default_args() {
        let src = include_str!("../examples/ts_probe/registrations.cpp");
        let api = parse_source(src).unwrap();
        let answer = api.constants.iter().find(|c| c.name == "answer").unwrap();
        assert_eq!(answer.ty, "int");
        assert_eq!(answer.value, "42");
        let ctors: Vec<_> = api.functions.iter().filter(|f| f.name == "Foo.new").collect();
        assert_eq!(ctors.len(), 2);
        let greet = api.functions.iter().find(|f| f.name == "greet").unwrap();
        assert_eq!(greet.params.len(), 2);
        assert_eq!(greet.params[1].name, "times");
        assert_eq!(greet.params[1].ty, "int");
        let reset = api.types[0].methods.iter().find(|f| f.name == "reset").unwrap();
        assert_eq!(reset.params.len(), 0);
        let over: Vec<_> = api.functions.iter().filter(|f| f.name == "pick").collect();
        assert_eq!(over.len(), 2);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;

    #[test]
    fn property_readonly_and_mutable() {
        let src = include_str!("../examples/ts_probe/properties.cpp");
        let api = parse_source(src).unwrap();
        let p = &api.types[0];
        let hp = p.fields.iter().find(|f| f.name == "hp").unwrap();
        assert_eq!(hp.ty, "int");
        assert!(!hp.read_only);
        let level = p.fields.iter().find(|f| f.name == "level").unwrap();
        assert_eq!(level.ty, "int");
        assert!(level.read_only);
        let id = p.fields.iter().find(|f| f.name == "id").unwrap();
        assert!(id.read_only);
    }
}

#[cfg(test)]
mod inheritance_tests {
    use super::*;

    #[test]
    fn bases_and_member_pointer_registration() {
        let src = include_str!("../examples/ts_probe/inheritance.cpp");
        let api = parse_source(src).unwrap();
        let derived = api.types.iter().find(|t| t.name == "Derived").unwrap();
        assert_eq!(derived.bases, vec!["Base".to_owned()]);
        let base_value = derived.fields.iter().find(|f| f.name == "base_value").unwrap();
        assert_eq!(base_value.ty, "int");
        let tick = api.functions.iter().find(|f| f.name == "tick").unwrap();
        assert_eq!(tick.params.len(), 1);
        assert_eq!(tick.params[0].name, "self");
        assert_eq!(tick.params[0].ty, "Derived");
        assert_eq!(tick.result, "int");
    }
}

#[cfg(test)]
mod assignment_style_tests {
    use super::*;

    #[test]
    fn assignment_style_members_properties_and_bases() {
        let src = include_str!("../examples/ts_probe/assignment_style.cpp");
        let api = parse_source(src).unwrap();
        let p = api.types.iter().find(|t| t.name == "player").unwrap();
        let hp = p.fields.iter().find(|f| f.name == "hp").unwrap();
        assert_eq!(hp.ty, "int");
        assert!(!hp.read_only);
        let bullets = p.fields.iter().find(|f| f.name == "bullets").unwrap();
        assert_eq!(bullets.ty, "int");
        assert!(bullets.read_only);
        let shoot = p.methods.iter().find(|f| f.name == "shoot").unwrap();
        assert_eq!(shoot.result, "bool");
        assert_eq!(shoot.params.len(), 1);
        assert_eq!(shoot.params[0].ty, "player");
        let armor = api.types.iter().find(|t| t.name == "armor").unwrap();
        assert_eq!(armor.bases, vec!["BaseObject".to_owned()]);
    }
}

#[cfg(test)]
mod macro_registration_tests {
    use super::*;

    #[test]
    fn registration_macros_and_call_constructor() {
        let src = include_str!("../examples/ts_probe/macro_registration.cpp");
        let api = parse_source(src).unwrap();
        let rect = api.types.iter().find(|t| t.name == "Rect").unwrap();
        assert_eq!(rect.call_operators,
            vec!["call(): Rect".to_owned(), "call(number, number): Rect".to_owned()]);
        let flag = api.constants.iter().find(|c| c.name == "FLAG_TEST").unwrap();
        assert_eq!(flag.value, "FLAG_TEST");
        assert!(api.functions.iter().any(|f| f.name == "IsReady"));
    }
}

#[cfg(test)]
mod cpp_doc_comment_tests {
    use super::*;

    #[test]
    fn reads_plain_doxygen_comment_above_function_definition() {
        let src = r#"
/*
Штука что-то делает.

@see MyClazz
*/
void m(int& m) {}

void register_api(sol::state& lua) {
    lua.set_function("m", &m);
}
"#;
        let api = parse_source(src).unwrap();
        let f = api.functions.iter().find(|f| f.name == "m").unwrap();
        assert_eq!(f.doc, "Штука что-то делает.");
        assert_eq!(f.see, vec!["MyClazz"]);
        assert_eq!(f.params[0].name, "m");
        assert_eq!(f.params[0].ty, "int");
        assert_eq!(f.result, "void");
    }
}

#[cfg(test)]
mod undeclared_class_member_tests {
    use super::*;

    /// `&Counter::add` is ambiguous without the class declaration: a data
    /// member pointer or a member function pointer. The `@param` comment is
    /// the only remaining evidence, and it must keep the method instead of
    /// degrading it to an untyped field.
    #[test]
    fn doc_comment_keeps_undeclared_member_function() {
        let src = r#"
        state.new_usertype<Counter>("Counter",
            "value", &Counter::value,
            /// @param n int
            "add", &Counter::add);
        "#;
        let api = parse_source(src).unwrap();
        let counter = &api.types[0];
        assert!(
            counter.fields.iter().all(|f| f.name != "add"),
            "`add` must not become a field: {:?}",
            counter.fields.iter().map(|f| &f.name).collect::<Vec<_>>()
        );
        let add = counter
            .methods
            .iter()
            .find(|m| m.name == "add")
            .expect("`add` should stay a method");
        assert!(add.method, "method flag must be set");
        assert_eq!(add.params.len(), 1, "params: {:?}", add.params);
        assert_eq!(add.params[0].name, "n");
        assert_eq!(add.params[0].ty, "int");
    }

    /// A data member pointer without a call-shaped doc comment stays a field.
    #[test]
    fn bare_member_pointer_stays_a_field() {
        let src = r#"
        state.new_usertype<Counter>("Counter",
            "value", &Counter::value);
        "#;
        let api = parse_source(src).unwrap();
        let counter = &api.types[0];
        assert!(counter.methods.is_empty(), "methods: {:?}", counter.methods.len());
        assert_eq!(counter.fields.len(), 1);
        assert_eq!(counter.fields[0].name, "value");
    }
}
