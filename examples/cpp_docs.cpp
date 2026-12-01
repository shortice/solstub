#include <sol/sol.hpp>
/*
Штука что-то делает.

@see MyClazz
*/
void m(int& m) {}

void register_api(sol::state& lua) {
    lua.set_function("m", &m);
}
