#include <sol/sol.hpp>

typedef int MyInt;
using Str = const char*;

struct Box { MyInt size; };

void twice() {}

void reg(sol::state& lua) {
    lua.set_function("twice", &twice);
    lua.set_function("twice", &twice);
    lua.new_usertype<Box>("Box", "size", &Box::size);
    lua.new_usertype<Box>("Box", "size", &Box::size);
}
