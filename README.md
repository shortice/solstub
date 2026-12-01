# solstub

Generate [LuaLS](https://github.com/LuaLS/lua-language-server) `.lua` stubs from a **live** `sol2` API. Instead of parsing C++ source or Lua scripts, solstub asks the C++ host to dump the registrations that actually exist in `sol::state`.

## Repository layout

- `src/` — Rust CLI and JSON → LuaLS generator.
- `cpp/solstub_bridge.hpp` — header-only C++ bridge (include after `sol/sol.hpp`).
- `examples/host_api_dump.cpp` — complete C++ host example using a usertype, overloaded function, constants and nested tables.
- `tests/cpp/smoke.cpp` — minimal C++ smoke test.
- `tests/cpp/vendor/` — Lua 5.4 sources used by the C++ tests only.

## Workflow

1. In the C++ host, call `solstub::describe()` **after all API registration**:

```cpp
#include <sol/sol.hpp>
#include "solstub_bridge.hpp"

sol::state state;
state.open_libraries(sol::lib::base);
state.set_function("hello", [] { return "world"; });

solstub::Options opts;
opts.module = "my_game";
opts.globals = {"hello"};             // whitelist to skip Lua standard library
opts.params["hello"] = {};           // optional: C++ parameter names are lost
opts.results["hello"] = "std::string";
opts.docs["hello"] = "Returns a greeting";
// sol2 stores usertype properties and methods both as C functions; mark
// methods explicitly when documenting usertypes.
opts.usertype_methods.insert("Counter.add");
solstub::describe(state, "api.json", opts);
```

2. Generate stubs:

```bash
cargo run -- generate api.json api.lua
cargo run -- check api.json
```

3. Point LuaLS at `api.lua` (or copy it into your Lua project) for completion and diagnostics.

## What the bridge reports

- Functions registered in global tables.
- Usertype methods/fields from sol2's registry metatables.
- Constants and nested-table values.
- Documentation and C++ type strings supplied via `Options`.

Because Lua does not retain C++ parameter names or signatures, use `Options` for precise annotations. C++ types are mapped to LuaLS types by `src/types.rs` (`int → integer`, `std::string → string`, `std::vector<T> → T[]`, `std::optional<T> → T|nil`, etc.).

## Example

See `examples/host_api_dump.cpp` for an annotated host, and `tests/cpp/smoke.json` for the JSON emitted by the smoke test. The generated Lua starts with `---@meta`, then `---@class` blocks for usertypes, function declarations with overload annotations, and constant assignments.

## Build and test

Rust:

```bash
cargo test --all-targets
```

C++ smoke test (from `tests/cpp`, with Lua 5.4 sources vendored here):

```bash
gcc -std=c11 -O0 -c vendor/*.c
g++ -std=c++20 -I../../cpp -I/workspace/jila/src/external -Ivendor -O0 \
  -o smoke smoke.cpp *.o -ldl
./smoke smoke.json
python3 -m json.tool smoke.json >/dev/null
```

The C++ bridge is tested against the sol2 3.5 single header vendored in Jila.

## Limitations

- Overloads collapse into one LuaLS function with `---@overload` annotations because sol2 stores them behind one C function.
- Variadic Lua functions are represented by a generic `arg1` parameter unless metadata is provided.
- Complex custom C++ types not listed in `src/types.rs` are passed through as LuaLS names.
- sol2 usertype properties and methods are both C functions; use `Options::usertype_methods` to distinguish them.
- Without explicit `field_types`, an undocumented usertype member is emitted as a generic `any` field rather than a fake callable signature.

## Plain sol2 source mode (no bridge required)

If you want the C++ file to contain only sol2 registrations, use `from-cpp`.
The C++ file does **not** include any solstub header and does **not** call
`describe()` or create `solstub::Options`.

```cpp
// examples/plain_sol2_api.cpp
#include <sol/sol.hpp>

/// Greets a person.
/// @param name std::string
/// @return std::string
state.set_function("greet", [](std::string name) { return "Hello " + name; });

state["MAX"] = 42;

/// A counter.
state.new_usertype<Counter>("Counter",
    /// @type int
    /// @readonly
    "value", &Counter::value,
    /// @param n int
    "add", &Counter::add);
```

```bash
solstub from-cpp examples/plain_sol2_api.cpp examples/plain_sol2_api.lua --module demo
```

Comments only need to describe what the API does. Types are inferred from the C++ code:

- lambda parameters and return expressions,
- free-function definitions registered with `&function`,
- struct/class field and method definitions used with `new_usertype<T>()`.

Optional `/// @param name std::string`, `/// @return std::string`, `/// @type int`
and `/// @readonly` tags remain supported when you want to override or add
information that is not visible in the source.

The full generated stub is in `examples/plain_sol2_api.lua`.
See `examples/no_type_comments.cpp` and `examples/no_type_comments.lua` for a
version with descriptive comments only and no explicit type tags.


## Multiple C++ files and headers

Pass several files or a directory. The parser reads definitions from all files
first, then resolves registrations wherever they occur.

```bash
# Just name the .cpp entry point; quoted #include dependencies are followed.
solstub from-cpp src/host.cpp app.lua --module app
```

`include/widget.hpp` defines `Widget`, `src/helpers.cpp` defines free functions
that take `const Widget&`, and `src/host.cpp` registers the type and functions.
The generated stub resolves `Widget` correctly even though the type is
registered in a different file than its definition.


## compile_commands.json, remote includes and templates

When headers are found through `compile_commands.json` (or CMake include
directories), just specify the `.cpp` files:

```bash
solstub from-cpp src/host.cpp app.lua --module app
```

The parser reads `-I` paths from `compile_commands.json` (searched next to the
input and in `build/`), follows quoted `#include` directives, and resolves
class definitions across all discovered files.

C++ templates and static class methods are supported:

```cpp
lua.new_usertype<Mem<int>>("MemInt",
    "value", &Mem<int>::value,
    "set", &Mem<int>::set,
    "kind", &Mem<int>::kind);
```

The generated stub uses the concrete template arguments (`integer` for
`Mem<int>`) and emits static functions as `MemInt.kind()` rather than methods
with `self`.


## CLI conveniences

`from-cpp` supports:

- `--dry-run` — print counts instead of writing the `.lua` file.
- `--stdout` — write the generated stub to stdout.
- `--header-note <TEXT>` — override the generated header note.
- `--include-dir <DIR>` — add an include path (repeatable, like `-I`).
- `--exclude <PATTERN>` — skip files by path substring (repeatable).
- `--verbose` — print discovered source files and include roots.

`check-cpp` validates C++ sources and prints the same counts without writing
anything:

```bash
solstub check-cpp src/host.cpp --include-dir include
solstub from-cpp src/host.cpp app.lua --dry-run
solstub from-cpp src/host.cpp app.lua --stdout --header-note 'Custom note'
```


## tree-sitter AST, typedef/using, overloads and deduplication

C++ facts are now read with `tree-sitter` + `tree-sitter-cpp` through
`src/ts_ast.rs`. This provides a real C++ parse tree for:

- `typedef` / `using` aliases (`typedef int MyInt;`, `using Str = std::string;`);
- free function definitions;
- struct/class field and method signatures.

Registration extraction remains in `cpp_parse.rs`, but it consults the AST for
types and signatures. `compile_commands.json` is still used as the source of
include paths.

`s ol::overload(...)` registrations are expanded into several LuaLS overload
signatures:

```cpp
lua.set_function("over", sol::overload(
    [](int x) { return x; },
    [](std::string s) { return s; }));
```

Repeated registrations of the same function/type/constant are de-duplicated,
including definitions coming from several discovered files.


### Namespaces, sized typedefs and assignment overloads

Tree-sitter AST handles namespaced types and qualified member expressions:

```cpp
namespace core {
  typedef unsigned long Count;
  struct Item { Count n; std::string name; };
}

lua.new_usertype<core::Item>("Item",
  "n", &core::Item::n,
  "name", &core::Item::name);
```

Both `sol::overload(...)` in `set_function` and assignment form are supported:

```cpp
lua["calc"] = sol::overload(
  [](int x) { return x; },
  [](std::string s) { return s; });
```

The generated stub uses the first signature as canonical and emits the
remaining ones as `---@overload`.

### Enums, multi-declarator fields and member lambdas

```cpp
enum class Mode { Fast = 1, Slow = 10 };

struct Vec3 { double x, y, z; };

lua.new_enum<Mode>("Mode",
  "Fast", Mode::Fast,
  "Slow", Mode::Slow);

lua.new_usertype<Vec3>("Vec3",
  "x", &Vec3::x,
  "y", &Vec3::y,
  "z", &Vec3::z,
  "len", [](const Vec3& v) { return 3.0; });
```

The generator:

- reads explicit enum values from the C++ `enum class`;
- infers `double` for every field in `double x, y, z;`;
- treats a member lambda as a method and infers its return type;
- removes the leading `self` parameter when the lambda already takes the
  userdata type.


### Registration variants

The parser now also handles:

- `lua.set("name", value)` constants, with type inferred from the literal;
- nested tables such as `lua["cfg"]["width"] = 800`;
- `sol::overload(&free1, &free2)` using resolved free-function signatures;
- `sol::constructors<Foo(), Foo(int)>()` -> `Foo.new(...)` overloads;
- default arguments such as `int times = 1`;
- non-static no-arg methods (`void reset() {}`) are not mistaken for static
  functions.

An infinite loop in `quoted_after` on unquoted tokens was also fixed.


### sol::property

Both mutable and read-only properties are recognized:

```cpp
lua.new_usertype<Player>("Player",
  "hp", sol::property(&Player::get_hp, &Player::set_hp),
  "level", sol::property(&Player::get_level),
  "id", sol::readonly_property(&Player::get_id));
```

The first form emits a normal field; the latter two emit
`<!-- readonly -->` annotations. The field type comes from the getter.


### Inheritance and member pointers

```cpp
struct Base { int base_value = 1; };
struct Derived : Base {
  int value = 2;
  int get() const { return value; }
};

lua.set_function("tick", &Derived::get);

lua.new_usertype<Derived>("Derived",
  sol::base_classes, sol::bases<Base>(),
  "value", &Derived::value,
  "base_value", &Base::base_value);
```

Generates:

```lua
---@class Derived : Base
---@field value integer
---@field base_value integer
Derived = {}

---@return integer
function tick(self: Derived) end
```

Member-pointer types are resolved from the class before `::`, not only from
the registered usertype.


### Assignment-style registration

sol2 often splits registration across statements:

```cpp
sol::usertype<player> player_type
    = lua.new_usertype<player>("player");

player_type["shoot"] = &player::shoot;
player_type["hp"] = sol::property(&player::get_hp, &player::set_hp);
player_type.set("bullets", sol::readonly(&player::bullets));

luaArmor[sol::base_classes]
    = sol::bases<BaseObject>();
```

These are now recognized too: fields, methods, mutable/readonly properties and
base classes are attached to the existing type definition.


### Macro registration and call constructors

Some hosts hide registrations behind macros:

```cpp
#define ADD_ENUM(x) lua[#x] = x
#define ADD_FUNCTION(x) lua.set_function(#x, x)

ADD_ENUM(FLAG_TEST);
ADD_FUNCTION(IsReady);
```

Simple registration macros of this form are expanded during parsing.
`sol::call_constructor` with `sol::factories(...)` produces callable class
annotations:

```lua
---@class Rect
---@operator call(): Rect
---@operator call(number, number): Rect
Rect = {}
```


## Documentation

The user-facing documentation is written in Rust (`src/docs.rs`) and rendered
by `src/site.rs`; the Rust API reference is generated by `cargo doc`.

```bash
cargo run -- docs site --rustdoc
```

CI builds the same site and deploys it to GitHub Pages. See
`.github/workflows/ci.yml` and `.github/workflows/pages.yml`.
