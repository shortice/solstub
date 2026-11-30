#include <sol/sol.hpp>
#include <iostream>
extern "C" { 
#include <lua.h>
}
struct Counter { int value = 0; void add(int n) { value += n; } int get() const { return value; } };
int main() {
 sol::state state; state.open_libraries(sol::lib::base);
 state.new_usertype<Counter>("Counter","value",&Counter::value,"get",&Counter::get,"add",&Counter::add);
 lua_State* L=state.lua_state(); lua_getfield(L,LUA_REGISTRYINDEX,"sol.Counter");
 std::cout << "registry[sol.Counter] type=" << lua_typename(L,lua_type(L,-1)) << "\n";
 if(lua_istable(L,-1)){ lua_pushnil(L); while(lua_next(L,-2)!=0){ std::cout<<lua_tostring(L,-2)<<"\n"; lua_pop(L,1);} }
}
