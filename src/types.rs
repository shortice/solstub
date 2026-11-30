//! Mapping from C++ / bridge types to Lua + LuaLS types.
//!
//! Lua has one numeric type, no unsigned/char distinctions, no bytes and no
//! nullable primitives. This mapping mirrors what sol2 pushes to Lua.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LuaType {
    Nil,
    Any,
    Boolean,
    Integer,
    Number,
    String,
    Table(Box<LuaType>),
    Array(Box<LuaType>),
    Function,
    UserData(String),
    Enum,
    Union(Vec<LuaType>),
}

impl LuaType {
    pub fn render(&self) -> String {
        match self {
            LuaType::Nil => "nil".into(),
            LuaType::Any => "any".into(),
            LuaType::Boolean => "boolean".into(),
            LuaType::Integer => "integer".into(),
            LuaType::Number => "number".into(),
            LuaType::String => "string".into(),
            LuaType::Table(v) => format!("table<{}>", v.render()),
            LuaType::Array(v) => format!("{}[]", v.render()),
            LuaType::Function => "fun(...)".into(),
            LuaType::UserData(name) => name.clone(),
            LuaType::Enum => "integer".into(),
            LuaType::Union(parts) => {
                let mut rendered: Vec<String> = parts.iter().map(LuaType::render).collect();
                rendered.sort();
                rendered.dedup();
                rendered.sort_by_key(|s| s == "nil");
                rendered.join("|")
            }
        }
    }

    pub fn accepts_nil(&self) -> bool {
        matches!(self, LuaType::Nil | LuaType::Any)
            || matches!(self, LuaType::Union(v) if v.iter().any(LuaType::accepts_nil))
    }
}

pub fn map_cpp(raw: &str) -> LuaType {
    let s = normalize(raw);

    if matches!(s.as_str(), "sol.function" | "sol.protected_function" | "function" | "fun(...)")
        || s.contains("(*)") || s.contains("(&)") || s.ends_with("*)")
    {
        return LuaType::Function;
    }

    if let Some(inner) = strip_template(&s, "std.optional")
        .or_else(|| strip_template(&s, "boost.optional"))
    {
        return match map_cpp(inner) {
            LuaType::Union(mut v) => { v.push(LuaType::Nil); LuaType::Union(v) }
            other => LuaType::Union(vec![other, LuaType::Nil]),
        };
    }

    if let Some(inner) = strip_template(&s, "std.vector")
        .or_else(|| strip_template(&s, "std.list"))
        .or_else(|| strip_template(&s, "std.deque"))
        .or_else(|| strip_template(&s, "sol.table"))
    {
        return LuaType::Array(Box::new(map_cpp(inner)));
    }
    if let Some(inner) = strip_template_pair(&s, "std.map")
        .or_else(|| strip_template_pair(&s, "std.unordered_map"))
    {
        return LuaType::Table(Box::new(map_cpp(inner.1)));
    }
    if let Some(inner) = strip_template(&s, "std.shared_ptr")
        .or_else(|| strip_template(&s, "std.unique_ptr"))
        .or_else(|| strip_template(&s, "sol.weak_ptr"))
    {
        return LuaType::UserData(map_cpp(inner).render());
    }
    if let Some(inner) = strip_template(&s, "Proxy") {
        return LuaType::UserData(format!("Proxy.{}", map_cpp(inner).render()));
    }

    match s.as_str() {
        "void" | "nil" | "nullptr" | "std.nullptr_t" | "nullptr_t" => LuaType::Nil,
        "bool" | "boolean" => LuaType::Boolean,
        "char" | "signed char" | "unsigned char" | "std.byte" => LuaType::Integer,
        "short" | "unsigned short" | "int" | "unsigned int" | "unsigned" | "long"
        | "unsigned long" | "long long" | "unsigned long long" | "size_t" | "ssize_t"
        | "std.size_t" | "std.int8_t" | "std.uint8_t" | "std.int16_t" | "std.uint16_t"
        | "std.int32_t" | "std.uint32_t" | "std.int64_t" | "std.uint64_t" | "int8_t"
        | "uint8_t" | "int16_t" | "uint16_t" | "int32_t" | "uint32_t" | "int64_t"
        | "uint64_t" | "Uint8" | "Sint8" | "Uint16" | "Sint16" | "Uint32" | "Sint32"
        | "Uint64" | "Sint64" | "ImS8" | "ImU8" | "ImS16" | "ImU16" | "ImS32"
        | "ImU32" | "ImS64" | "ImU64" | "ImGuiID" | "integer" => LuaType::Integer,
        "float" | "double" | "long double" | "number" | "ImVec2" | "ImVec4" => LuaType::Number,
        "std.string" | "std.string_view" | "string_view" | "string" | "const char."
        | "char." | "char const." => LuaType::String,
        "table" => LuaType::Table(Box::new(LuaType::Any)),
        "userdata" | "lightuserdata" => LuaType::Any,
        "any" | "" | "auto" | "object" => LuaType::Any,
        other => {
            if is_enum_name(other) { LuaType::Enum } else { LuaType::UserData(other.to_owned()) }
        }
    }
}

fn normalize(raw: &str) -> String {
    let mut s = raw.trim().to_owned();
    loop {
        let prev = s.clone();
        for prefix in ["const ", "volatile ", "struct ", "class ", "enum ", "typename "] {
            if let Some(rest) = s.strip_prefix(prefix) { s = rest.trim().to_owned(); }
        }
        for suffix in [" const", " volatile", "&&", "&"] {
            if let Some(rest) = s.strip_suffix(suffix) { s = rest.trim().to_owned(); }
        }
        s = s.replace("::", ".");
        s = s.replace("const char*", "const char.");
        s = s.replace("char const*", "char const.");
        s = s.replace("char*", "char.");
        if s == prev { break; }
    }
    s
}

pub fn is_enum_name(s: &str) -> bool {
    s.starts_with("ImGui") || s.starts_with("SDL_") || s.contains("Flags")
        || s.contains("Enum") || (s.ends_with("_t") && !s.starts_with("std."))
        || (s.starts_with("E") && s.chars().nth(1).is_some_and(|c| c.is_uppercase()))
}

fn strip_template<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.strip_prefix(prefix)?.trim_start().strip_prefix('<')?.strip_suffix('>').map(str::trim)
}

fn strip_template_pair<'a>(s: &'a str, prefix: &str) -> Option<(&'a str, &'a str)> {
    let inner = strip_template(s, prefix)?;
    let mut depth = 0;
    for (i, c) in inner.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ',' if depth == 0 => return Some((inner[..i].trim(), inner[i + 1..].trim())),
            _ => {}
        }
    }
    None
}

#[allow(dead_code)]
pub fn render_param(name: &str, cpp_type: &str, optional: bool) -> String {
    render_param_ex(name, cpp_type, optional, false)
}

pub fn render_param_ex(name: &str, cpp_type: &str, optional: bool, required: bool) -> String {
    let ty = map_cpp(cpp_type);
    let safe = if is_identifier(name) { name.to_owned() } else { "arg".to_owned() };
    if !required && (optional || ty.accepts_nil()) {
        format!("{}?: {}", safe, ty.render())
    } else {
        format!("{}: {}", safe, ty.render())
    }
}

pub fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Turn an arbitrary Lua key into an identifier LuaLS can annotate.
/// Dotted names stay dotted only when every segment is already an identifier.
pub fn safe_annotation_name(s: &str) -> String {
    let parts: Vec<&str> = s.split('.').collect();
    let mut out: Vec<String> = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        let p = part.trim();
        if is_identifier(p) {
            out.push(p.to_owned());
        } else {
            let mut safe: String = p.chars().map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }
            }).collect();
            if safe.is_empty() || safe.as_bytes()[0].is_ascii_digit() {
                safe.insert(0, '_');
            }
            // Avoid collisions with generated sanitized names.
            if i == 0 && safe == "self" { safe = "_self".into(); }
            out.push(safe);
        }
    }
    out.join(".")
}

/// Name suitable for an assignment target. Non-identifier segments become
/// `_G["..."]` only at top level; nested paths use bracket syntax.
pub fn safe_assignment_path(s: &str) -> String {
    let parts: Vec<&str> = s.split('.').collect();
    let mut out = String::new();
    for (i, part) in parts.iter().enumerate() {
        let p = *part;
        let seg = if is_identifier(p) {
            p.to_owned()
        } else {
            format!("[{:?}]", p)
        };
        if i == 0 {
            if seg.starts_with('[') {
                out.push_str("_G");
                out.push_str(&seg);
            } else {
                out.push_str(&seg);
            }
        } else if seg.starts_with('[') {
            out.push_str(&seg);
        } else {
            out.push('.');
            out.push_str(&seg);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_mapping() {
        assert_eq!(map_cpp("int").render(), "integer");
        assert_eq!(map_cpp("bool").render(), "boolean");
        assert_eq!(map_cpp("std::string_view").render(), "string");
        assert_eq!(map_cpp("const char*").render(), "string");
        assert_eq!(map_cpp("double").render(), "number");
        assert_eq!(map_cpp("void").render(), "nil");
    }

    #[test]
    fn integer_quirks_of_lua() {
        assert_eq!(map_cpp("unsigned long long").render(), "integer");
        assert_eq!(map_cpp("uint8_t").render(), "integer");
        assert_eq!(map_cpp("char").render(), "integer");
        assert_eq!(map_cpp("ImU32").render(), "integer");
    }

    #[test]
    fn containers_and_optional() {
        assert_eq!(map_cpp("std::vector<std::string>").render(), "string[]");
        assert_eq!(map_cpp("const std::vector<int>&").render(), "integer[]");
        assert_eq!(map_cpp("std::map<std::string, int>").render(), "table<integer>");
        assert_eq!(map_cpp("std::optional<std::string>").render(), "string|nil");
    }

    #[test]
    fn userdata_and_callable() {
        assert_eq!(map_cpp("sol::function").render(), "fun(...)");
        assert_eq!(map_cpp("std::shared_ptr<Proxy<sqlite3>>").render(), "Proxy.sqlite3");
        assert_eq!(map_cpp("Jila::FsState").render(), "Jila.FsState");
    }

    #[test]
    fn explicit_self_is_required_even_for_any() {
        assert_eq!(render_param_ex("self", "any", false, true), "self: any");
        assert_eq!(render_param("x", "any", false), "x?: any");
    }

    #[test]
    fn optional_param_marks_question_mark() {
        assert_eq!(render_param("x", "int", true), "x?: integer");
        assert_eq!(render_param("name", "std::string", false), "name: string");
        assert_eq!(render_param("db", "KvDataBase", false), "db: KvDataBase");
    }
}
