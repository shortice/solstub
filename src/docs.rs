//! User-facing documentation for solstub, embedded in the Rust binary.
//!
//! The [`crate::site`] generator turns these constants into the GitHub Pages site,
//! so the docs are versioned, tested and reviewed together with the parser.

/// Short package description used on the landing page.
pub const TAGLINE: &str =
    "Generate LuaLS stubs from sol2 C++ registrations — no runtime instrumentation required.";

/// Quick-start snippet shown on the landing page.
pub const QUICKSTART: &str = r#"
# One C++ registration file -> one LuaLS stub file
solstub from-cpp src/host.cpp api.lua --module my_game --include-dir include

# Check the same sources without writing a file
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
    ("Macros", "Simple one-parameter object-like macros such as #define ADD_ENUM(x) lua[#x] = x are expanded."),
    ("Types", "Aliases, namespaces, templates, nested tables, std::optional, std::vector, std::map and custom types."),
    ("Docs in comments", "/// @param, /// @return, /// @type and /// @readonly override or enrich inferred signatures."),
    ("Includes", "Quoted #include files, -I include dirs and compile_commands.json are followed."),
    ("Deduplication", "Repeated functions, types and constants are merged across files."),
    ("Validation", "from-cpp and check-cpp with --dry-run, --stdout and --verbose."),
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
    ("solstub docs [OUT]", "Build this documentation site."),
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
cargo run -- docs site
"#;

/// The C++ side of the walkthrough.
pub const TUTORIAL_CPP: &str = r#"#include <sol/sol.hpp>
#include <string>

/// Greets a person.
/// @param name std::string
/// @return std::string
state.set_function("greet", [](std::string name) {
    return "Hello " + name;
});

/// A counter.
state.new_usertype<Counter>("Counter",
    /// @type int
    /// @readonly
    "value", &Counter::value,
    /// @param n int
    "add", &Counter::add);

state["MAX"] = 42;
"#;

/// The Lua stub produced from `TUTORIAL_CPP`.
pub const TUTORIAL_LUA: &str = r#"---@meta demo
--- Generated from the sol2 registrations of the C++ host.

---@class Counter
---@field value integer <!-- readonly -->
Counter = {}

---@return any
function Counter.add(self: Counter, n: integer) end

--- Greets a person.
---@return string
function greet(name: string) end

---@type integer
MAX = 42
"#;

/// Explanation of the C++ -> Lua transformation.
pub const TUTORIAL_NOTES: &[(&str, &str)] = &[
    ("set_function(\"greet\", lambda)", "becomes `function greet(name: string): string end`; the `/// @return` tag supplies the return type."),
    ("new_usertype<Counter>", "becomes `---@class Counter` with a `Counter = {}` value."),
    ("\"value\", &Counter::value", "becomes `---@field value integer <!-- readonly -->` because `/// @readonly` is present."),
    ("\"add\", &Counter::add", "becomes `Counter.add(self: Counter, n: integer)`; the member function gets an explicit `self`."),
    ("state[\"MAX\"] = 42", "becomes `---@type integer MAX = 42`."),
];

/// `compile_commands.json` guide.
pub const COMPILE_COMMANDS: &str = r#"
# CMake can write the compilation database for you
cmake -S . -B build -DCMAKE_EXPORT_COMPILE_COMMANDS=ON

# Point solstub at the entry point; quoted #include files are followed
solstub from-cpp src/host.cpp api.lua --module my_game

# Inspect what solstub discovered
solstub check-cpp src/host.cpp --verbose
"#;

/// Explanation of the `compile_commands.json` flow.
pub const COMPILE_NOTES: &[(&str, &str)] = &[
    ("Where it looks", "`compile_commands.json` next to the input file and in a `build/` directory."),
    ("What it reads", "`-I` include directories from the compilation database."),
    ("What it follows", "Quoted `#include` directives from all discovered sources."),
    ("Manual override", "`--include-dir DIR` adds include paths even without a compilation database."),
    ("Exclusions", "`--exclude PATTERN` skips files by path substring; repeat it as needed."),
];
