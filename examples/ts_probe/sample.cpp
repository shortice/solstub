#include <sol/sol.hpp>
#include <string>

typedef int MyInt;
using Str = std::string;

struct Counter {
    int value = 0;
    void add(int n) { value += n; }
};

void greet(std::string name) {}

void reg(sol::state& lua) {
    lua.set_function("greet", &greet);
    lua.set_function("over", sol::overload(
        [](int x) { return x; },
        [](std::string s) { return s; }));
    lua.new_usertype<Counter>("Counter", "value", &Counter::value, "add", &Counter::add);
}
