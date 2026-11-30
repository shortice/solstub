// Minimal compile/run smoke test for solstub_bridge.hpp using Jila's sol2.
#include "solstub_bridge.hpp"
#include <iostream>

struct Counter {
    int value = 0;
    void add(int n) { value += n; }
    int get() const { return value; }
};

int main(int argc, char** argv) {
    if (argc != 2) return 2;
    sol::state state;
    state.open_libraries(sol::lib::base, sol::lib::string, sol::lib::table, sol::lib::math);

    state.set_function("greet", [](std::string name) { return "Hello " + name; });
    state.set_function("greet", []() { return std::string("Hello"); });
    state["MAX"] = 42;
    state["TITLE"] = "demo";
    state["flags"] = state.create_table();
    state["flags"]["Alpha"] = 1;
    state["flags"]["Beta"] = 2;

    state.new_usertype<Counter>("Counter",
        "value", &Counter::value,
        "get", &Counter::get,
        "add", &Counter::add);

    solstub::Options opts;
    opts.module = "smoke";
    opts.globals = {"greet"};
    opts.constants = {"MAX", "TITLE", "flags.Alpha", "flags.Beta"};
    opts.params["greet"] = {{"name", "std::string", false}};
    opts.params["Counter.add"] = {{"n", "int", false}};
    opts.results["greet"] = "std::string";
    opts.results["Counter.get"] = "int";
    opts.docs["greet"] = "Greets a person.\nWith a second line.";
    opts.docs["Counter"] = "A simple counter.";
    opts.docs["Counter.value"] = "Current value";
    opts.field_types["Counter.value"] = "int";
    opts.read_only.insert("Counter.value");
    opts.usertypes.insert("Counter");
    opts.usertype_methods.insert("Counter.add");
    opts.usertype_methods.insert("Counter.get");
    opts.usertype_methods.insert("Widget.id");

    if (!solstub::describe(state, argv[1], opts)) {
        std::cerr << "describe failed\n";
        return 1;
    }
    return 0;
}
