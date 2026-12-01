//! The neutral API description emitted by the C++ bridge.
//!
//! The Rust generator never reads C++ source: it consumes this JSON, which is
//! produced from the *live* `sol::state` after the host registered its API.

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Param {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    #[serde(default)]
    pub params: Vec<Param>,
    #[serde(default = "default_any")]
    pub result: String,
    #[serde(default)]
    pub doc: String,
    #[serde(default)]
    pub method: bool,
}

fn default_any() -> String {
    "any".to_owned()
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub is_static: bool,
    #[serde(default)]
    pub doc: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeDef {
    pub name: String,
    #[serde(default)]
    pub bases: Vec<String>,
    #[serde(default)]
    pub call_operators: Vec<String>,
    #[serde(default)]
    pub doc: String,
    #[serde(default)]
    pub fields: Vec<Field>,
    #[serde(default)]
    pub methods: Vec<Function>,
    #[serde(default)]
    pub constructors: Vec<Function>,
    #[serde(default)]
    pub has_constructor: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Constant {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub value: String,
    #[serde(default)]
    pub doc: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Api {
    #[serde(default = "default_module")]
    pub module: String,
    #[serde(default)]
    pub functions: Vec<Function>,
    #[serde(default)]
    pub types: Vec<TypeDef>,
    #[serde(default)]
    pub constants: Vec<Constant>,
}

fn default_module() -> String {
    "api".to_owned()
}

impl Api {
    pub fn from_json(s: &str) -> serde_json::Result<Self> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_optional_fields_have_sane_defaults() {
        let api = Api::from_json(
            r#"{"functions":[{"name":"F"}],"types":[{"name":"T"}],"constants":[]}"#,
        )
        .unwrap();
        assert_eq!(api.module, "api");
        assert_eq!(api.functions[0].result, "any");
        assert!(!api.types[0].has_constructor);
    }
}
