//! Reference tables: capabilities, CLI, type mapping and limitations.

/// Compact capability index; the guide explains each item with examples.
pub const FEATURES: &[(&str, &str)] = &[
    ("Functions", "set_function, lambdas, function pointers, free functions."),
    ("Overloads", "sol::overload(...) and repeated registrations."),
    ("Usertypes", "new_usertype<T>() with fields, methods and static functions."),
    ("Properties", "sol::property, sol::property(get), sol::readonly_property."),
    ("Constructors", "sol::constructors<...>() -> T.new(...) overloads."),
    ("Call constructors", "sol::call_constructor + sol::factories -> ---@operator call."),
    ("Inheritance", "sol::bases<...>() -> ---@class Derived : Base."),
    ("Enums", "new_enum<T>() with values from enum class definitions."),
    ("Constants/tables", "lua[\"KEY\"] = value and nested lua[\"CFG\"][\"width\"]."),
    ("Types", "Built-ins, aliases, namespaces, templates, std::optional/vector/map, custom types."),
    ("Doc tags", "/// @param, /// @return, /// @type, /// @readonly."),
    ("Includes", "Quoted #include, --include-dir, compile_commands.json."),
    ("Config file", "solstub.yaml selects files by glob or regex and supplies output, module and options."),
    ("Provenance", "Every stub lists its source files as project-relative paths."),
    ("Macros", "Simple object-like registration macros."),
    ("Deduplication", "Repeated registrations are merged across all files."),
    ("Output modes", "Write file, --dry-run counts, --stdout generated stub."),
];

/// Full CLI reference including all flags.
pub const CLI_OPTIONS: &[(&str, &str)] = &[
    ("solstub from-cpp PROJECT", "Generate stubs from a project directory holding solstub.yaml. The path is the only argument needed."),
    ("solstub from-cpp INPUT... -o OUT.lua", "Generate without a config: name the inputs and the output file explicitly."),
    ("solstub from-cpp INPUT... OUT.lua", "Historical form. A trailing .lua path is read as the output file."),
    ("--config FILE", "Use FILE instead of auto-discovering solstub.yaml in a project directory."),
    ("-o, --output FILE", "Destination .lua file. Defaults to `output:` in the config."),
    ("--module NAME", "Override the ---@meta NAME module name."),
    ("--types-only", "Emit declarations only; skip runtime class tables and constant assignments."),
    ("--header-note TEXT", "Replace the generated header note."),
    ("--include-dir DIR", "Add an include search directory. Repeatable, like -I."),
    ("--exclude PATTERN", "Skip files matching PATTERN (glob, re:<regex> or substring). Repeatable."),
    ("--dry-run", "Parse and print counts instead of writing the output file."),
    ("--stdout", "Print generated stub to stdout instead of writing a file."),
    ("--verbose", "Print the config, project root, discovered sources and include roots."),
    ("solstub check-cpp INPUT...", "Parse and validate sources; print functions/types/constants counts."),
    ("solstub docs [OUT]", "Build this documentation site into OUT (default: site)."),
];

/// Type mapping examples.
pub const TYPE_MAP: &[(&str, &str)] = &[
    ("int, unsigned char, bool", "integer / boolean"),
    ("float, double, long double", "number"),
    ("std::string, const char*", "string"),
    ("std::vector<T>, std::list<T>", "T[]"),
    ("std::map<K, V>", "table<K, V>"),
    ("std::optional<T>", "T|nil"),
    ("sol::function", "fun(...)"),
    ("template Foo<int>", "concrete type from template argument"),
    ("using X = Y; typedef Y X;", "alias resolved to Y"),
    ("Custom C++ type", "LuaLS class name"),
];

/// Known limitations.
pub const LIMITATIONS: &[(&str, &str)] = &[
    ("Not a C++ compiler", "Syntactic tree-sitter parser; no template instantiation or expression evaluation."),
    ("Macro scope", "Only simple one-parameter object-like registration macros are expanded."),
    ("Preprocessor", "Conditional compilation is not evaluated; both branches may be parsed."),
    ("Runtime signatures", "Lua does not retain C++ signatures; use annotation tags for precision."),
    ("Unknown types", "Types outside the mapping pass through as LuaLS names."),
    ("Variadics", "Variadic functions become a generic arg unless metadata is supplied."),
    ("Emission values", "Class tables/constants are emitted by default; use --types-only for declarations only."),
    ("Undeclared member pointers", "Without the class declaration `&Class::member` cannot be told apart from a data member; add a `@param` comment to keep it a method."),
];

/// Build instructions embedded in the docs site.
pub const BUILD: &str = r#"
cargo test --all-targets
cargo run -- docs site
"#;
