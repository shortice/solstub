#include <sol/sol.hpp>
#include <string>

namespace core {
  typedef unsigned long Count;
  struct Item { Count n; std::string name; };
  Count calc(Count x) { return x; }
}

void reg(sol::state& lua) {
  /// Calculate.
  lua.set_function("calc", sol::overload(
    [](int x) { return x; },
    [](std::string s) { return s; }));
  lua["calc2"] = sol::overload(
    [](int x) { return x; },
    [](std::string s) { return s; });
  lua.new_usertype<core::Item>("Item",
    "n", &core::Item::n,
    "name", &core::Item::name);
}
