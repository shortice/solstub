# solstub

Generate [LuaLS](https://github.com/LuaLS/lua-language-server) `.lua` stubs from ordinary C++ `sol2` registration code. solstub reads the source with a tree-sitter backed Rust parser; no runtime instrumentation is required.

## Repository layout

- `src/` — Rust CLI, parser and LuaLS generator.
- `examples/` — plain C++ sol2 registration examples and generated stubs.
- `tests/` — Rust unit/integration tests.

## Quick start

solstub reads ordinary C++ sol2 registration code directly. No runtime instrumentation is required.

1. Write a normal sol2 host registration file:

```cpp
#include <sol/sol.hpp>

struct Counter {
  int value = 0;
  void add(int n) { value += n; }
};

void register_api(sol::state& lua) {
  lua.new_usertype<Counter>("Counter",
    "value", &Counter::value,
    "add", &Counter::add);

  lua.set_function("hello", [] { return std::string("world"); });
  lua["MAX"] = 42;
}
```

2. Describe the project once in `solstub.yaml` (see
   [Project configuration](#project-configuration-solstubyaml)):

```yaml
output: gen/api.lua
module: my_game
include:
  - "src/**/*.cpp"
exclude:
  - "vendor/**"
include_dirs:
  - include
```

3. Generate LuaLS stubs. With a config the project path is the only argument:

```bash
cargo run -- from-cpp .
```

4. Point LuaLS at `gen/api.lua` (or copy it into your Lua project) for
   completion and diagnostics.

## What `from-cpp` understands

- Global functions from `set_function`, `lua["name"] = ...` and macro wrappers.
- Usertypes, fields, methods, mutable/read-only properties and inheritance.
- `sol::overload`, `sol::factories`, `sol::constructors`, default arguments.
- Constants, nested tables, enums, aliases and qualified names.
- Multiple C++ files with quoted includes and `compile_commands.json` roots.

Types are inferred from C++ where possible, then mapped to LuaLS types by
`src/types.rs` (`int → integer`, `float → number`, `std::string → string`,
`std::vector<T> → T[]`, `std::optional<T> → T|nil`, etc.).

## Build and test

```bash
cargo test --all-targets
cargo run -- docs site
```

## Limitations

- This is a syntactic parser backed by tree-sitter, not a C++ compiler.
- Preprocessor macros are only expanded for simple one-argument registration
  wrappers; arbitrary conditional compilation is not evaluated.
- Complex custom C++ types not listed in `src/types.rs` are passed through as
  LuaLS names.
- Overloads collapse into one LuaLS function with `---@overload` annotations.
- Variadic Lua functions are represented by generic `arg1` parameters unless
  comment tags provide metadata.
- Some sol2 registration idioms may need explicit `/// @param`, `/// @return`,
  `/// @type` or `/// @readonly` tags.

## Registration source examples

The C++ file does **not** include any solstub header and does **not** call
custom runtime helpers.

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
solstub from-cpp src/host.cpp -o app.lua --module app

# Or let solstub.yaml pick the entry points (see above).
solstub from-cpp .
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


## Project configuration (`solstub.yaml`)

Repeating globs, include directories and the module name on every invocation is
noise. A config file records them once, so the command line collapses to the
project path:

```bash
solstub from-cpp .
```

solstub looks for the config inside the directory you pass, in this order:
`solstub.yaml`, `solstub.yml`, `.solstub.yaml`, `.solstub.yml`. Passing a plain
file never auto-discovers a config — use `--config FILE` for that.

```yaml
# solstub.yaml
project: .                  # root for every relative path below
output: gen/project_api.lua # written by `solstub from-cpp .`
module: project_api         # value of ---@meta

include:                    # files to convert; empty = all C++ files
  - "src/**/*.cpp"

exclude:                    # always wins over include
  - 're:.*_test\.cpp$'
  - "vendor/**"

include_dirs:               # extra -I roots
  - include

types_only: false           # declarations without runtime tables
header_note: Generated by solstub. Do not edit.
```

| Key | Meaning |
| --- | --- |
| `project` | Root every other path resolves against. Default: the directory holding the config. |
| `output` | Stub file to write, relative to `project`. |
| `module` | Value of `---@meta`. |
| `include` | Files to convert. Empty or absent means every discovered C++ file. |
| `exclude` | Files to skip. Always wins over `include`. |
| `include_dirs` | Extra include search roots, relative to `project`. |
| `types_only` | Emit declarations only, without class tables and constant values. |
| `header_note` | Replace the generated header note. |

### Patterns

`include` and `exclude` entries are matched against the path relative to the
project root, always with `/` separators. Three styles mix freely:

| Pattern | Behaviour |
| --- | --- |
| `src/**/*.cpp` | Glob. `**` crosses directories, so this also matches `src/a.cpp`. |
| `*.cpp` | Glob without a slash, so it also matches the bare file name at any depth. |
| `'re:.*_test\.cpp$'` | Regex after the `re:` prefix, used verbatim — anchor it yourself. |
| `generated` | No wildcard, so it is a plain substring of the relative path. |

Things worth knowing:

- **Quote regexes with single quotes.** YAML double quotes reject `\.`, so
  write `'re:.*_test\.cpp$'`, not `"re:.*_test\.cpp$"`.
- **`exclude` beats `include`.** A file matched by both is skipped.
- **`include` selects entry points.** Headers reached through `#include` are
  still parsed, unless `exclude` drops them.
- **Unknown keys fail.** A typo such as `modul:` is an error rather than a
  silently ignored setting.
- **CLI flags win.** `--module`, `-o`, `--types-only`, `--include-dir` and
  `--exclude` override the config.

The complete example lives in [`examples/project`](examples/project), and an
integration test runs it end to end.

## Where the stub came from

Every generated stub names its inputs as paths relative to the project root,
always with forward slashes:

```lua
--- Generated by solstub. Do not edit.
---@meta project_api
--- Generated from the sol2 registrations of the C++ host.
--- Sources (relative to the project root):
---   include/helpers.hpp
---   include/widget.hpp
---   src/helpers.cpp
---   src/host.cpp
```

The same file reached through several include roots is listed once. Without a
config the paths are relative to the working directory and the header says so.

## CLI conveniences

`from-cpp` supports:

- `-o, --output <FILE>` — destination stub. Defaults to `output:` in the config.
- `--config <FILE>` — use a specific config instead of auto-discovery.
- `--dry-run` — print counts instead of writing the `.lua` file.
- `--stdout` — write the generated stub to stdout.
- `--header-note <TEXT>` — override the generated header note.
- `--include-dir <DIR>` — add an include path (repeatable, like `-I`).
- `--exclude <PATTERN>` — skip files matching a glob, `re:<regex>` or substring (repeatable).
- `--verbose` — print the config, project root, discovered sources and include roots.

With a config, the project path is the only required argument:

```bash
solstub from-cpp .
solstub from-cpp . -o /tmp/preview.lua --module other
```

Without one, name the inputs and the output. A trailing `.lua` path is still
read as the output, so the historical form keeps working:

```bash
solstub from-cpp src/host.cpp -o app.lua --module app
solstub from-cpp src/host.cpp app.lua --module app   # same thing
solstub from-cpp src/host.cpp app.lua --dry-run
solstub from-cpp src/host.cpp app.lua --stdout --header-note 'Custom note'
```

`check-cpp` validates C++ sources and prints the same counts without writing
anything:

```bash
solstub check-cpp .
solstub check-cpp src/host.cpp --include-dir include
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
by `src/site.rs`. It includes a full C++ → Lua walkthrough and a
`compile_commands.json` guide.

```bash
cargo run -- docs site
```

CI builds the same site and deploys it to GitHub Pages. See
`.github/workflows/ci.yml` and `.github/workflows/pages.yml`.
