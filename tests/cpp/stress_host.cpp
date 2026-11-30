// Stress bridge: cyclic table, non-string keys, duplicate metadata paths,
// constants that are tables/functions, missing globals, repeated usertypes.
#include "solstub_bridge.hpp"
#include <iostream>

struct A { int x=0; void f() {} };
struct B { int y=0; void g() {} };

int main(int argc, char** argv) {
    if (argc != 2) return 2;
    sol::state lua;
    lua.open_libraries(sol::lib::base, sol::lib::table);
    auto root = lua.create_table();
    root["self"] = root;
    root[1] = "numeric-key";
    root["fn"] = []() { return 1; };
    root["sub"] = lua.create_table();
    root["sub"]["back"] = root;
    lua["root"] = root;
    lua["table_const"] = lua.create_table();
    lua["fn_const"] = []() {};
    lua["nilish"] = sol::nil;
    lua.new_usertype<A>("A", "x", &A::x, "f", &A::f);
    lua.new_usertype<B>("B", "y", &B::y, "g", &B::g);

    solstub::Options opts;
    opts.module = "stress";
    opts.globals = {"root", "table_const", "fn_const", "missing", "nilish", "A", "B"};
    opts.constants = {"table_const", "fn_const", "nilish", "root.self", "root.sub.back", "root.fn"};
    opts.usertypes = {"A", "B", "A"};
    opts.usertype_methods.insert("A.f");
    opts.usertype_methods.insert("B.g");
    opts.params["A.f"] = {};
    opts.params["B.g"] = {};
    bool ok = solstub::describe(lua, argv[1], opts);
    std::cout << "describe=" << ok << "\n";
    return ok ? 0 : 1;
}
