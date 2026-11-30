#include <sol/sol.hpp>
#include <iostream>
struct Counter { int value=0; void add(int n){value+=n;} int get() const {return value;} };
int main(){
 sol::state lua; lua.open_libraries(sol::lib::base);
 lua.new_usertype<Counter>("Counter","value",&Counter::value,"get",&Counter::get,"add",&Counter::add);
 lua_State* L=lua.lua_state();
 lua_getfield(L,LUA_REGISTRYINDEX,"sol.Counter");
 for (const char* k : {"value","get","add"}) {
   lua_getfield(L,-1,k);
   std::cout<<k<<" type="<<lua_typename(L,lua_type(L,-1))<<" c="<<lua_iscfunction(L,-1)
     <<" upvalues="<<lua_absindex(L,-1)<<"\n";
   lua_pop(L,1);
 }
}
