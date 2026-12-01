#include <sol/sol.hpp>

struct Base { int base_value = 1; };
struct Derived : Base {
  int value = 2;
  int get() const { return value; }
};

void reg(sol::state& lua) {
  lua.set_function("tick", &Derived::get);

  lua.new_usertype<Derived>("Derived",
    sol::base_classes, sol::bases<Base>(),
    sol::no_constructor,
    "value", &Derived::value,
    "base_value", &Base::base_value);
}
