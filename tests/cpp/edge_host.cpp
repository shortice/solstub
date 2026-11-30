// Adversarial C++ host: no metadata, nested tables, conflicting options,
// missing usertype, duplicate constant paths. Exercises bridge robustness.
#include "solstub_bridge.hpp"
#include <iostream>

struct Widget { int id = 0; };

int main(int argc, char** argv) {
    if (argc != 2) return 2;
    sol::state lua;
    lua.open_libraries(sol::lib::base, sol::lib::table);
    lua.set_function("plain", []() { return 1; });
    lua["nested"] = lua.create_table();
    lua["nested"]["value"] = 3;
    lua["nested"]["deep"] = lua.create_table();
    lua["nested"]["deep"]["flag"] = true;
    lua["str"] = "a\"b\\c";
    lua["num"] = 1.25;
    lua["boolean"] = false;
    lua.new_usertype<Widget>("Widget", "id", &Widget::id);

    solstub::Options opts;
    opts.module = "edge";
    opts.globals = {"plain", "missing", "nested", "str", "num", "boolean", "Widget"};
    opts.constants = {"str", "num", "boolean", "nested.value", "nested.deep.flag", "missing.deep", "nested.missing"};
    opts.usertypes = {"Widget", "Missing"};
    opts.usertype_methods.insert("Counter.add");
    opts.usertype_methods.insert("Counter.get");
    // Intentionally no params/results/docs/field_types for most entries.
    opts.params["plain"] = {{"1bad", "int", false}};
    bool ok = solstub::describe(lua, argv[1], opts);
    std::cout << "describe=" << ok << "\n";
    return ok ? 0 : 1;
}
