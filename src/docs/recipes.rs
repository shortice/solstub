//! Extra recipes: complete C++ snippets with their LuaLS counterparts.

/// Detailed recipes for common registration patterns.
pub const RECIPES: &[(&str, &str, &str)] = &[
    (
        "Multiple files and headers",
        r#"// include/widget.hpp
struct Widget { int width; void resize(int w) {} };

// src/host.cpp
#include "widget.hpp"
lua.new_usertype<Widget>("Widget",
    "width", &Widget::width,
    "resize", &Widget::resize);"#,
        r#"solstub from-cpp src/host.cpp api.lua --include-dir include

---@class Widget
---@field width integer
Widget = {}

function Widget.resize(self: Widget, w: integer) end"#,
    ),
    (
        "Templates and aliases",
        r#"template<class T> struct Box { T value; };
using IntBox = Box<int>;

lua.new_usertype<IntBox>("IntBox", "value", &IntBox::value);"#,
        r#"---@class IntBox
---@field value integer
IntBox = {}"#,
    ),
    (
        "Assignment-style registration",
        r#"auto t = lua.new_usertype<Player>("Player");
t["hp"] = &Player::hp;
t["heal"] = &Player::heal;
t.set("level", sol::readonly(&Player::level));
t[sol::base_classes] = sol::bases<Base>();"#,
        r#"---@class Player : Base
---@field hp integer
---@field level integer <!-- readonly -->
Player = {}

function Player.heal(self: Player, amount: integer) end"#,
    ),
    (
        "Member lambdas",
        r#"lua.new_usertype<Vec3>("Vec3",
    "x", &Vec3::x,
    "len", [](const Vec3& v) { return 3.0; });"#,
        r#"---@class Vec3
---@field x number
Vec3 = {}

---@return number
function Vec3.len(self: Vec3) end"#,
    ),
    (
        "Global constants only",
        r#"lua["MAX"] = 42;
lua["TITLE"] = "demo";"#,
        r#"---@type integer
MAX = 42

---@type string
TITLE = "demo""#,
    ),
];
