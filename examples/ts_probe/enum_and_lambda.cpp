#include <sol/sol.hpp>
#include <string>

struct Vec3 { double x, y, z; };
enum class Mode { Fast = 1, Slow = 10 };

void reg(sol::state& lua) {
  lua.new_enum<Mode>("Mode",
    "Fast", Mode::Fast,
    "Slow", Mode::Slow);

  lua.new_usertype<Vec3>("Vec3",
    "x", &Vec3::x,
    "y", &Vec3::y,
    "z", &Vec3::z,
    "len", [](const Vec3& v) { return 3.0; });

  lua.set_function("hello", [](const std::string& who) {
    return "hi " + who;
  });
}
