//! User-facing documentation for solstub, embedded in the Rust binary.
//!
//! The [`crate::site`] generator turns these constants into the GitHub Pages site,
//! so the docs are versioned, tested and reviewed together with the parser.

/// Short package description used on the landing page.
pub const TAGLINE: &str =
    "Generate LuaLS stubs from sol2 C++ registrations — no runtime instrumentation required.";

/// Quick-start snippet shown on the landing page.
pub const QUICKSTART: &str = r#"
# Generate from sol2 C++ registration code
solstub from-cpp src/host.cpp api.lua --module my_game --include-dir include

# Check sources without writing anything
solstub check-cpp src/host.cpp --include-dir include
"#;

/// Supported sol2 registration forms.
pub const FEATURES: &[(&str, &str)] = &[
        ("Plain C++ source mode", "`from-cpp` reads ordinary sol2 registration calls without runtime instrumentation."),
    ("Usertypes", "new_usertype<T>(), fields, methods, static functions, constructors and bases."),
    ("Assignment style", "t[\"key\"] = &T::member, t.set(...), sol::readonly, sol::property and t[sol::base_classes] = sol::bases<...>()."),
    ("Overloads", "sol::overload(...), sol::constructors<...>() and repeated registrations are emitted as LuaLS overloads."),
    ("Enums", "new_enum<T>() with values resolved from enum class definitions."),
    ("Properties", "Mutable sol::property and read-only sol::property/readonly_property annotated with <!-- readonly -->."),
    ("Inheritance", "sol::base_classes + sol::bases<...>() in inline and assignment forms."),
    ("Call constructors", "sol::call_constructor with sol::factories(...) emits ---@operator call(...) annotations."),
    ("Macros", "Simple one-parameter registration macros such as #define ADD_ENUM(x) lua[#x] = x are expanded."),
    ("Types", "Aliases, namespaces, templates, nested tables, std::optional, std::vector, std::map and custom types."),
    ("Docs in comments", "/// @param, /// @return, /// @type and /// @readonly override or enrich inferred signatures."),
    ("Includes", "Quoted #include files, -I include dirs and compile_commands.json are followed."),
    ("Deduplication", "Repeated functions, types and constants are merged across files."),
    ("Validation", "from-cpp, check-cpp and docs subcommands with --dry-run, --stdout and --verbose."),
];

/// Known limitations, stated explicitly to avoid surprises.
pub const LIMITATIONS: &[(&str, &str)] = &[
    ("Not a C++ compiler", "The source parser is syntactic and tree-sitter backed; it does not instantiate arbitrary templates or evaluate C++ expressions."),
    ("Macro scope", "Only simple one-parameter object-like macros whose body registers Lua values are expanded. Complex variadic/conditional macros are ignored."),
    ("Runtime signatures", "Lua does not retain C++ parameter names or signatures. Use comment tags for precise metadata."),
    ("Unknown types", "C++ types not listed in the type map pass through as LuaLS type names; verify them in your editor."),
    ("Variadics", "Variadic Lua functions are represented by a generic arg unless metadata is supplied."),
    ("Emission values", "Class tables and constants are emitted as runtime assignments by default; use --types-only for declarations only."),
];

/// CLI reference rows: command, description.
pub const COMMANDS: &[(&str, &str)] = &[
    ("solstub from-cpp INPUT.cpp OUTPUT.lua", "Generate stubs from sol2 C++ registrations."),
    ("solstub check-cpp INPUT.cpp", "Validate C++ sources and print counts."),
    ("solstub docs [OUT] [--rustdoc]", "Build this documentation site; --rustdoc also runs cargo doc."),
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
    ("Custom C++ type", "LuaLS class name"),
];

/// Build instructions embedded in the docs site.
pub const BUILD: &str = r#"
cargo test --all-targets
cargo run -- docs site --rustdoc
"#;
