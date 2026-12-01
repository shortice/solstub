//! tree-sitter backed AST facts used by the syntactic sol2 parser.
//!
//! We still keep the registration extractor in `cpp_parse`, but type details
//! come from a real C++ parse tree here: aliases, function definitions and
//! class members are read from the grammar rather than ad-hoc string scans.

use std::collections::HashMap;

use tree_sitter::Node;

#[derive(Debug, Clone, Default)]
pub struct AstDb {
    /// `typedef int MyInt;` / `using Str = std::string;`
    pub aliases: HashMap<String, String>,
    /// Free function definitions, by name.
    pub functions: HashMap<String, crate::cpp_signature::Signature>,
    /// Class/struct members, keyed by `Type::member`.
    pub members: HashMap<String, crate::cpp_signature::Signature>,
}

impl AstDb {
    pub fn parse(source: &str) -> Self {
        let mut db = AstDb::default();
        let mut parser = tree_sitter::Parser::new();
        let language: tree_sitter::Language = tree_sitter_cpp::LANGUAGE.into();
        if parser.set_language(&language).is_err() {
            return db;
        }
        let Some(tree) = parser.parse(source, None) else { return db; };
        let bytes = source.as_bytes();
        let root = tree.root_node();
        collect(root, bytes, &mut db);
        db
    }

    /// Resolve aliases recursively (with a depth guard).
    pub fn resolve_alias(&self, ty: &str) -> String {
        let mut cur = ty.trim().to_owned();
        for _ in 0..8 {
            let Some(next) = self.aliases.get(&cur) else { break; };
            if *next == cur { break; }
            cur = next.clone();
        }
        cur
    }

    pub fn class_member(&self, class: &str, member: &str) -> Option<crate::cpp_signature::Signature> {
        let base = class.split('<').next().unwrap_or(class).trim();
        self.members.get(&format!("{}::{}", base, member)).cloned()
    }
}

fn text(node: Node, src: &[u8]) -> String {
    node.utf8_text(src).unwrap_or("").trim().to_owned()
}

fn collect(node: Node, src: &[u8], db: &mut AstDb) {
    match node.kind() {
        "type_definition" => {
            let mut cur = node.walk();
            let children: Vec<_> = node.children(&mut cur).collect();
            if children.first().map(|n| n.kind()) == Some("typedef") {
                let name_node = children.iter().find(|n| n.kind() == "type_identifier");
                let ty_node = children.iter().find(|n| {
                    is_type_node(n.kind())
                        && name_node.is_some_and(|nn| std::ptr::eq(*n, nn)) == false
                });
                if let (Some(ty), Some(name)) = (ty_node, name_node) {
                    db.aliases.insert(text(*name, src), text(*ty, src));
                }
            }
        }
        "alias_declaration" => {
            if let (Some(name), Some(ty)) = (child(node, "type_identifier", src), child(node, "type_descriptor", src)) {
                db.aliases.insert(name, ty);
            }
        }
        "function_definition" => {
            if let Some(sig) = function_signature(node, src) {
                db.functions.insert(sig.1.clone(), sig.0);
            }
        }
        "struct_specifier" | "class_specifier" => {
            let class = child(node, "type_identifier", src).unwrap_or_default();
            let mut body_cur = node.walk();
            let body_opt = node.children(&mut body_cur)
                .find(|n| n.kind() == "field_declaration_list");
            if let Some(body) = body_opt {
                let mut cur = body.walk();
                for member in body.children(&mut cur) {
                    let is_fn = member.kind() == "function_definition";
                    let is_field = member.kind() == "field_declaration";
                    if !is_fn && !is_field { continue; }
                    let Some(name_node) = find_identifier(member) else { continue; };
                    let name = text(name_node, src);
                    let mut sig = if is_fn {
                        function_signature(member, src).map(|s| s.0).unwrap_or_default()
                    } else {
                        let mut cur2 = member.walk();
                        let ty = member.children(&mut cur2)
                            .find(|n| is_type_node(n.kind()))
                            .map(|n| text(n, src))
                            .unwrap_or_else(|| "any".into());
                        let mut s = crate::cpp_signature::Signature::default();
                        s.result = ty;
                        s
                    };
                    if member.kind() == "field_declaration" {
                        sig.params.clear();
                    }
                    db.members.insert(format!("{}::{}", class, name), sig);
                }
            }
        }
        _ => {}
    }
    let mut cur = node.walk();
    for child in node.children(&mut cur) {
        collect(child, src, db);
    }
}

fn is_type_node(kind: &str) -> bool {
    matches!(kind,
        "primitive_type" | "sized_type_specifier" | "type_identifier" | "qualified_identifier"
        | "type_descriptor" | "template_type" | "template_instantiation_type")
}

fn child<'a>(node: Node<'a>, kind: &str, src: &[u8]) -> Option<String> {
    let mut cur = node.walk();
    let found = node.children(&mut cur).find(|n| n.kind() == kind).map(|n| text(n, src));
    found
}


fn find_identifier(node: Node) -> Option<Node> {
    if matches!(node.kind(), "identifier" | "field_identifier") { return Some(node); }
    let mut cur = node.walk();
    for child in node.children(&mut cur) {
        if let Some(found) = find_identifier(child) { return Some(found); }
    }
    None
}

/// Returns (signature, function name).
fn function_signature(node: Node, src: &[u8]) -> Option<(crate::cpp_signature::Signature, String)> {
    let mut cur = node.walk();
    let declarator = node.children(&mut cur)
        .find(|n| matches!(n.kind(), "function_declarator" | "abstract_function_declarator"))?;
    let mut dcur = declarator.walk();
    let name_node = declarator.children(&mut dcur)
        .find(|n| matches!(n.kind(), "identifier" | "field_identifier"))?;
    let name = text(name_node, src);
    let params_node = declarator.children(&mut dcur)
        .find(|n| n.kind() == "parameter_list")?;
    let params_text = text(params_node, src);
    let params_text = params_text.trim_start_matches('(').trim_end_matches(')');
    let params: Vec<(String, String)> = crate::cpp_signature::parse_params(params_text)
        .into_iter().map(|(n, t)| (n, t)).collect();
    let mut sig = crate::cpp_signature::Signature {
        params,
        result: "void".into(),
    };
    let mut ncur = node.walk();
    for child in node.children(&mut ncur) {
        if is_type_node(child.kind()) {
            sig.result = text(child, src);
        }
    }
    if sig.result == "auto" {
        sig.result = "any".into();
    }
    Some((sig, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aliases_and_functions() {
        let src = r#"
            typedef int MyInt;
            using Str = std::string;
            struct Counter {
                int value = 0;
                void add(int n) {}
            };
            Str greet(MyInt x) { return ""; }
        "#;
        let db = AstDb::parse(src);
        assert_eq!(db.resolve_alias("MyInt"), "int");
        assert_eq!(db.resolve_alias("Str"), "std::string");
        assert_eq!(db.functions.get("greet").unwrap().params[0].1, "MyInt");
        assert_eq!(db.members.get("Counter::value").unwrap().result, "int");
        assert_eq!(db.members.get("Counter::add").unwrap().params[0].0, "n");
    }
}
