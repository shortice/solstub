#include <sol/sol.hpp>

struct Rect {
  float x = 0;
  float y = 0;
};

#define ADD_ENUM(x) \
  lua[#x] = x
#define ADD_FUNCTION(x) \
  lua.set_function(#x, x)

#define FLAG_TEST 2
bool IsReady() { return true; }

void reg(sol::state& lua) {
  lua.new_usertype<Rect>("Rect",
    sol::call_constructor, sol::factories(
      []() { return Rect{}; },
      [](float x, float y) { return Rect{x, y}; }),
    "x", &Rect::x,
    "y", &Rect::y);

  ADD_ENUM(FLAG_TEST);
  ADD_FUNCTION(IsReady);
}
