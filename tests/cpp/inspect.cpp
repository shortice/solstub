#include "solstub_bridge.hpp"
#include <iostream>
extern "C" {
#include <lua.h>
}

struct Counter { int value = 0; void add(int n) { value += n; } int get() const { return value; } };

static void dump_registry(lua_State* L) {
    lua_pushnil(L);
    while (lua_next(L, LUA_REGISTRYINDEX) != 0) {
        if (lua_type(L, -2) == LUA_TSTRING) {
            std::cout << "registry key: " << lua_tostring(L, -2) << " type=" << lua_typename(L, lua_type(L, -1)) << "\n";
        }
        lua_pop(L, 1);
    }
}

int main() {
    sol::state state;
    state.open_libraries(sol::lib::base);
    state.new_usertype<Counter>("Counter", "value", &Counter::value, "get", &Counter::get, "add", &Counter::add);
    lua_State* L = state.lua_state();
    dump_registry(L);
    lua_getglobal(L, "Counter");
    std::cout << "Counter global type: " << lua_typename(L, lua_type(L, -1)) << "\n";
    if (lua_istable(L, -1)) {
        lua_pushnil(L);
        while (lua_next(L, -2) != 0) {
            std::cout << "  member " << lua_tostring(L, -2) << "\n";
            lua_pop(L, 1);
        }
    }
    lua_pop(L, 1);
}
