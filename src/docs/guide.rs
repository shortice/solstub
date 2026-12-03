//! Human-readable guide: one feature at a time, with C++ → Lua examples.

/// Short package description used on the landing page.
pub const TAGLINE: &str =
    "Generate LuaLS stubs from sol2 C++ registrations — no runtime instrumentation required.";

/// Quick-start snippet shown on the landing page.
pub const QUICKSTART: &str = r#"
# With a solstub.yaml the project path is the only argument
solstub from-cpp .

# Without a config, name the inputs and the output
solstub from-cpp src/host.cpp -o api.lua --module my_game --include-dir include

# Check sources without writing anything
solstub check-cpp .
"#;

/// The small complete example that opens the guide.
pub const START_CPP: &str = r#"#include <sol/sol.hpp>
#include <string>

struct Counter {
    int value = 0;
    void add(int n) { value += n; }
};

void register_api(sol::state& lua) {
    lua.set_function("hello", [] { return std::string("world"); });
    lua.new_usertype<Counter>("Counter",
        "value", &Counter::value,
        "add", &Counter::add);
    lua["MAX"] = 42;
}
"#;

/// The Lua stub produced from `START_CPP`.
pub const START_LUA: &str = r#"---@meta my_game
--- Generated from the sol2 registrations of the C++ host.

---@class Counter
---@field value integer
Counter = {}

function Counter.add(self: Counter, n: integer) end

---@return string
function hello() end

---@type integer
MAX = 42
"#;

/// Plain-English explanation of the opening example.
pub const START_NOTES: &[(&str, &str)] = &[
    ("set_function(\"hello\", ...)", "You registered a global Lua function. solstub writes `function hello() end` and infers `string` from the lambda's `return` expression."),
    ("new_usertype<Counter>", "You exposed a C++ class. solstub writes `---@class Counter`, its fields, and `Counter = {}` so Lua sees the class table at runtime."),
    ("\"value\", &Counter::value", "A data member becomes `---@field value integer`. Integer comes from the C++ field type."),
    ("\"add\", &Counter::add", "A member function becomes `Counter.add(self, n)`. The `self` argument is added automatically because this is a method."),
    ("lua[\"MAX\"] = 42", "A constant assignment becomes `---@type integer MAX = 42`. LuaLS now knows the type and value."),
];

/// A single guide chapter: concept, reason, C++ input, Lua output.
pub const GUIDE_SECTIONS: &[(&str, &str, &str, &str)] = &[
    (
        "1. Global functions",
        "Use set_function when Lua should call a free function or lambda directly. solstub emits a top-level Lua function; parameter names and types come from the lambda or function definition.",
        r#"lua.set_function("greet", [](std::string name) {
    return "Hello " + name;
});
lua.set_function("clamp", &clamp);"#,
        r#"---@return string
function greet(name: string) end

---@return integer
function clamp(value: integer, low: integer, high: integer) end"#,
    ),
    (
        "2. Overloaded functions",
        "Lua has no real overloads, so register several C++ functions with sol::overload. solstub writes the first signature as the main function and the rest as ---@overload annotations.",
        r#"lua.set_function("combine", sol::overload(
    [](int a, int b) { return a + b; },
    [](std::string a, std::string b) { return a + b; }));"#,
        r#"---@return integer
---@overload fun(a: string, b: string): string
function combine(a: integer, b: integer) end"#,
    ),
    (
        "3. Classes and usertypes",
        "new_usertype exposes a C++ struct/class to Lua. solstub turns it into a LuaLS class with fields and methods. Members registered by pointer keep their C++ types.",
        r#"struct Player { int hp = 100; void heal(int amount) {} };
lua.new_usertype<Player>("Player",
    "hp", &Player::hp,
    "heal", &Player::heal);"#,
        r#"---@class Player
---@field hp integer
Player = {}

function Player.heal(self: Player, amount: integer) end"#,
    ),
    (
        "4. Read-only fields and properties",
        "Use sol::readonly when Lua may read but not write a field. Use sol::property for getter/setter pairs. solstub marks read-only values with <!-- readonly --> so LuaLS warns on assignment.",
        r#"lua.new_usertype<Player>("Player",
    "id", sol::readonly(&Player::id),
    "hp", sol::property(&Player::get_hp, &Player::set_hp),
    "level", sol::property(&Player::get_level));"#,
        r#"---@class Player
---@field id integer <!-- readonly -->
---@field hp integer
---@field level integer <!-- readonly -->
Player = {}"#,
    ),
    (
        "5. Constructors and callable classes",
        "sol::constructors<T()>() becomes T.new(...). sol::call_constructor with sol::factories makes the class table callable; solstub emits ---@operator call annotations.",
        r#"lua.new_usertype<Rect>("Rect",
    sol::constructors<Rect(), Rect(int, int)>(),
    sol::call_constructor, sol::factories([] { return Rect{}; }));"#,
        r#"---@class Rect
---@operator call(): Rect
---@operator call(integer, integer): Rect
Rect = {}


function Rect.new() end
---@overload fun(integer, integer): Rect
function Rect.new() end"#,
    ),
    (
        "6. Inheritance",
        "When a usertype has sol::bases<Base>(), solstub writes a LuaLS class inheritance relation. Members from the base can still be registered explicitly.",
        r#"lua.new_usertype<Derived>("Derived",
    sol::base_classes, sol::bases<Base>(),
    "value", &Derived::value);"#,
        r#"---@class Derived : Base
---@field value integer
Derived = {}"#,
    ),
    (
        "7. Enums",
        "new_enum exposes an enum class as a Lua table. solstub reads the enum values from the C++ definition and emits each member as a typed constant.",
        r#"enum class Mode { Fast = 1, Slow = 10 };
lua.new_enum<Mode>("Mode",
    "Fast", Mode::Fast,
    "Slow", Mode::Slow);"#,
        r#"---@class Mode
Mode = {}
Mode.Fast = 1
Mode.Slow = 10"#,
    ),
    (
        "8. Constants and nested tables",
        "Assignments to lua[\"KEY\"] are global constants. Assignments to lua[\"CFG\"][\"width\"] form nested tables; solstub emits the table chain and typed values.",
        r#"lua["VERSION"] = "1.2.3";
lua["CFG"] = lua.create_table();
lua["CFG"]["width"] = 800;"#,
        r#"---@type string
VERSION = "1.2.3"

CFG = CFG or {}
---@type integer
CFG.width = 800"#,
    ),
    (
        "10. Comments on the C++ function itself",
        "You do not have to put documentation above state.set_function. Write a plain comment (/// or a /* ... */ Doxygen block) above the C++ function definition. solstub matches the &function name in the registration, copies the prose and @see, and still infers parameters and return type from the definition. A void function gets no ---@return line; @param can be omitted because int& m already says the name and type.",
        r#"/*
Штука что-то делает.

@see MyClazz
*/
void m(int& m) {}

void register_api(sol::state& lua) {
    lua.set_function("m", &m);
}"#,
        r#"--- Штука что-то делает.
--- @see MyClazz
function m(m: integer) end"#,
    ),
    (
        "9. Annotation tags",
        "When inference is not enough, put a short /// comment right above the registration. Tags add docs and force exact C++ types.",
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
    (
        "11. Macros and assignment style",
        "Many projects register through macros or split usertype setup across statements. solstub expands simple macros and attaches t[\"key\"] / t.set(...) to the existing usertype.",
        r#"#define ADD_ENUM(x) lua[#x] = x
ADD_ENUM(FLAG_TEST);

auto player = lua.new_usertype<Player>("Player");
player["hp"] = &Player::hp;
player.set("shoot", &Player::shoot);"#,
        r#"---@class Player
---@field hp integer
Player = {}

function Player.shoot(self: Player) end

FLAG_TEST = FLAG_TEST -- enum value if defined"#,
    ),
];

/// Aliases used by the tutorial page.
pub const TUTORIAL_CPP: &str = START_CPP;
pub const TUTORIAL_LUA: &str = START_LUA;
pub const TUTORIAL_NOTES: &[(&str, &str)] = START_NOTES;

/// Command sequence for projects with include directories.
pub const COMPILE_COMMANDS: &str = r#"
# Let CMake write build/compile_commands.json
cmake -S . -B build -DCMAKE_EXPORT_COMPILE_COMMANDS=ON

# Entry point is enough: quoted #include files are followed
solstub from-cpp src/host.cpp api.lua --module my_game

# Inspect discovery and generated counts
solstub check-cpp src/host.cpp --verbose
solstub from-cpp src/host.cpp api.lua --dry-run
solstub from-cpp src/host.cpp api.lua --stdout
"#;

/// Plain-English notes for include handling.
pub const COMPILE_NOTES: &[(&str, &str)] = &[
    ("Where it looks", "solstub searches for compile_commands.json next to the input file and in build/."),
    ("What it reads", "-I include paths from the compilation database become include roots."),
    ("What it follows", "Quoted #include files are parsed too, so a class defined in a header resolves when registered in a .cpp."),
    ("Manual override", "--include-dir DIR adds an include root; repeat it as needed."),
    ("Exclusions", "--exclude PATTERN skips files by path substring, useful for vendor code."),
];
