use tree_sitter::{Node, Parser};
fn walk(n: Node, src: &[u8]) {
    if matches!(n.kind(), "field_declaration" | "primitive_type" | "field_identifier" | "init_declarator" | "comma_expression") {
        println!("{}: {:?}", n.kind(), n.utf8_text(src).unwrap());
    }
    let mut c=n.walk();
    for x in n.children(&mut c) { walk(x, src); }
}
fn main() {
    let src = std::fs::read("/tmp/probe2.cpp").unwrap();
    let mut p = Parser::new();
    p.set_language(&tree_sitter_cpp::LANGUAGE.into()).unwrap();
    let tree = p.parse(&src, None).unwrap();
    walk(tree.root_node(), &src);
}
