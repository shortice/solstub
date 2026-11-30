#include "solstub_bridge.hpp"
#include <iostream>
int main(int argc,char** argv){
 sol::state lua; lua.open_libraries(sol::lib::base, sol::lib::table);
 auto t=lua.create_table(); t["a"]=t; lua["t"]=t;
 solstub::Options o; o.module="cycle"; o.globals={"t"}; o.constants={"t.a","t.a.a"};
 bool ok=solstub::describe(lua,argv[1],o); std::cout<<ok<<"\n"; return ok?0:1;
}
