#include <sol/sol.hpp>
#include <string>

struct Foo {
  Foo() {}
  Foo(int n) {}
  int value = 0;
  void tick(int dt) {}
  void reset() {}
};

int one() { return 1; }
int two(int x) { return x; }

void reg(sol::state& lua) {
  lua.set("answer", 42);
  lua["cfg"]["width"] = 800;

  lua.set_function("pick", sol::overload(&one, &two));

  lua.new_usertype<Foo>("Foo",
    sol::constructors<Foo(), Foo(int)>(),
    "value", &Foo::value,
    "tick", &Foo::tick,
    "reset", &Foo::reset);

  lua.set_function("greet", [](std::string name, int times = 1) {
    return name;
  });
}
