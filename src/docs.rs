//! Extended user-facing documentation for solstub, embedded in the Rust binary.
//!
//! The [`crate::site`] generator turns these constants into the GitHub Pages site,
//! so the docs are versioned, tested and reviewed together with the parser.

/// Short package description used on the landing page.
pub const TAGLINE: &str =
    "Generate LuaLS stubs from sol2 C++ registrations — no runtime instrumentation required.";

/// Quick-start snippet shown on the landing page.
pub const QUICKSTART: &str = r#"
# One entry C++ file -> one LuaLS stub file
solstub from-cpp src/host.cpp api.lua --module my_game --include-dir include

# Check sources without writing anything
solstub check-cpp src/host.cpp --include-dir include
"#;

/// Feature index shown on the dedicated capabilities page.
pub const FEATURES: &[(&str, &str)] = &[
    ("Functions", "`lua.set_function(name, fn)`, `lua[\"name\"] = fn`, lambdas, free functions, function pointers and `sol::overload(...)`."),
    ("Usertypes", "`lua.new_usertype<T>(name, ...)`, including fields, methods, static functions, properties, constructors and bases."),
    ("Assignment style", "`t[\"key\"] = &T::member`, `t.set(...)`, `t[sol::base_classes] = sol::bases<Base>()`."),
    ("Properties", "`sol::property(get, set)`, `sol::property(get)` and `sol::readonly_property(get)` become fields; read-only forms get `<!-- readonly -->`."),
    ("Constructors", "`sol::constructors<T(), T(int)>()` becomes `T.new(...)` overloads."),
    ("Call constructors", "`sol::call_constructor` + `sol::factories(...)` emits `---@operator call(...)` annotations."),
    ("Inheritance", "`sol::base_classes` + `sol::bases<...>()` in inline and assignment forms produces `---@class Derived : Base`."),
    ("Enums", "`lua.new_enum<T>()` with values resolved from `enum class` definitions."),
    ("Constants and tables", "`lua[\"KEY\"] = value`, `lua.set(\"KEY\", value)` and nested tables such as `lua[\"cfg\"][\"width\"] = 800`."),
    ("Types", "Built-in C++ to LuaLS mapping, typedef/using aliases, namespaces, templates, `std::optional<T>`, `std::vector<T>`, `std::map<K,V>` and custom types."),
    ("Doc comments", "`/// @param name TYPE`, `/// @return TYPE`, `/// @type TYPE` and `/// @readonly` enrich or override inferred signatures."),
    ("Includes", "Quoted `#include` files, repeated `--include-dir DIR`, and `-I` paths from `compile_commands.json`."),
    ("Macros", "Simple object-like registration macros such as `#define ADD_ENUM(x) lua[#x] = x` are expanded."),
    ("Deduplication", "Repeated functions, types, constants and overloads are merged across all discovered files."),
    ("Output modes", "Write a `.lua` file, print counts with `--dry-run`, or print the generated stub with `--stdout`."),
];

/// Detailed usage recipes with C++ and Lua snippets.
pub const RECIPES: &[(&str, &str, &str)] = &[
    (
        "Global functions and overloads",
        r#"lua.set_function("greet", [](std::string name) { return "Hello " + name; });
lua.set_function("over", sol::overload(
    [](int x) { return x; },
    [](std::string s) { return s; }));"#,
        r#"---@return string
function greet(name: string) end

---@return integer
---@overload fun(s: string): string
function over(x: integer) end"#,
    ),
    (
        "Usertype fields, methods and static functions",
        r#"struct Counter { int value = 0; void add(int n) {} static int kind() { return 1; } };
lua.new_usertype<Counter>("Counter",
    "value", &Counter::value,
    "add", &Counter::add,
    "kind", &Counter::kind);"#,
        r#"---@class Counter
---@field value integer
Counter = {}

function Counter.add(self: Counter, n: integer) end
function Counter.kind() end"#,
    ),
    (
        "Properties and readonly fields",
        r#"lua.new_usertype<Player>("Player",
    "hp", sol::property(&Player::get_hp, &Player::set_hp),
    "level", sol::property(&Player::get_level),
    "id", sol::readonly_property(&Player::get_id));"#,
        r#"---@class Player
---@field hp integer
---@field level integer <!-- readonly -->
---@field id integer <!-- readonly -->
Player = {}"#,
    ),
    (
        "Constructors, call operators and inheritance",
        r#"lua.new_usertype<Rect>("Rect",
    sol::constructors<Rect(), Rect(int, int)>(),
    sol::call_constructor, sol::factories([] { return Rect{}; }));
lua.new_usertype<Derived>("Derived",
    sol::base_classes, sol::bases<Base>(),
    "value", &Derived::value);"#,
        r#"---@class Rect
---@operator call(): Rect
---@operator call(integer, integer): Rect
Rect = {}

---@class Derived : Base
---@field value integer
Derived = {}"#,
    ),
    (
        "Enums, constants and nested tables",
        r#"enum class Mode { Fast = 1, Slow = 10 };
lua.new_enum<Mode>("Mode", "Fast", Mode::Fast, "Slow", Mode::Slow);
lua["VERSION"] = "1.2.3";
lua["CFG"] = lua.create_table();
lua["CFG"]["width"] = 800;"#,
        r#"---@class Mode
Mode = {}
Mode.Fast = 1
Mode.Slow = 10

---@type string
VERSION = "1.2.3"
CFG = CFG or {}
---@type integer
CFG.width = 800"#,
    ),
    (
        "Doc tags on a registration",
        r#"/// Clamps an integer.
/// @param value int
/// @param low int
/// @param high int
/// @return int
lua.set_function("clamp", &clamp);"#,
        r#"--- Clamps an integer.
---@return integer
function clamp(value: integer, low: integer, high: integer) end"#,
    ),
];

/// Full CLI reference including all flags.
pub const CLI_OPTIONS: &[(&str, &str)] = &[
    ("solstub from-cpp INPUT... OUTPUT.lua", "Generate LuaLS stubs from one or more C++ sources, directories or include-resolved entry points."),
    ("--module NAME", "Override the `---@meta NAME` module name."),
    ("--types-only", "Emit declarations only; skip runtime class tables and constant assignments."),
    ("--header-note TEXT", "Replace the generated `--- Generated by solstub. Do not edit.` header note."),
    ("--include-dir DIR", "Add an include search directory. Repeatable, like `-I`."),
    ("--exclude PATTERN", "Skip discovered files whose path contains PATTERN. Repeatable."),
    ("--dry-run", "Parse and print counts instead of writing OUTPUT.lua."),
    ("--stdout", "Print the generated stub to stdout instead of writing OUTPUT.lua."),
    ("--verbose", "Print discovered sources and include roots."),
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

/// Known limitations, stated explicitly to avoid surprises.
pub const LIMITATIONS: &[(&str, &str)] = &[
    ("Not a C++ compiler", "The parser is syntactic and tree-sitter backed; it does not instantiate arbitrary templates or evaluate C++ expressions."),
    ("Macro scope", "Only simple one-parameter object-like macros whose body registers Lua values are expanded."),
    ("Preprocessor", "Conditional compilation is not evaluated; both branches may be parsed."),
    ("Runtime signatures", "Lua does not retain C++ parameter names or signatures. Use comment tags for precise metadata."),
    ("Unknown types", "C++ types not listed in the type map pass through as LuaLS type names."),
    ("Variadics", "Variadic Lua functions are represented by a generic arg unless metadata is supplied."),
    ("Emission values", "Class tables and constants are emitted as runtime assignments by default; use --types-only for declarations only."),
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
    ("set_function(\"greet\", lambda)", "becomes `function greet(name: string)`; `/// @return std::string` supplies the return type."),
    ("new_usertype<Counter>", "becomes `---@class Counter` and a `Counter = {}` runtime table."),
    ("\"value\", &Counter::value", "becomes `---@field value integer <!-- readonly -->` because `/// @readonly` is present."),
    ("\"add\", &Counter::add", "becomes `Counter.add(self: Counter, n: integer)`; member functions get `self`."),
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

# If the database is elsewhere, add its include roots manually
solstub from-cpp src/host.cpp api.lua --module my_game --include-dir include
"#;

/// Explanation of the `compile_commands.json` flow.
pub const COMPILE_NOTES: &[(&str, &str)] = &[
    ("Where it looks", "`compile_commands.json` next to the input file and in a `build/` directory."),
    ("What it reads", "`-I` include directories from the compilation database."),
    ("What it follows", "Quoted `#include` directives from all discovered sources."),
    ("Manual override", "`--include-dir DIR` adds include paths even without a compilation database."),
    ("Exclusions", "`--exclude PATTERN` skips files by path substring; repeat it as needed."),
    ("Debugging", "`--verbose` prints discovered source files and include roots; `--dry-run` prints counts."),
];
