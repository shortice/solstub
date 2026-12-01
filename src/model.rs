//! The neutral API description produced by the C++ source parser.
//!
//! The Rust generator consumes this model after `cpp_parse` reads ordinary
//! sol2 registration code; no runtime instrumentation is involved.

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: String,
    pub optional: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub result: String,
    pub doc: String,
    pub method: bool,
    pub see: Vec<String>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub ty: String,
    pub read_only: bool,
    pub is_static: bool,
    pub doc: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TypeDef {
    pub name: String,
    pub bases: Vec<String>,
    pub call_operators: Vec<String>,
    pub doc: String,
    pub fields: Vec<Field>,
    pub methods: Vec<Function>,
    pub constructors: Vec<Function>,
    pub has_constructor: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Constant {
    pub name: String,
    pub ty: String,
    pub value: String,
    pub doc: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Api {
    pub module: String,
    pub functions: Vec<Function>,
    pub types: Vec<TypeDef>,
    pub constants: Vec<Constant>,
}

