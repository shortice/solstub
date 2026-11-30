// Plain sol2 registration file. No solstub headers, Options or describe() calls.
// Generate stubs: solstub from-cpp examples/plain_sol2_api.cpp examples/plain_sol2_api.lua
#include <sol/sol.hpp>

/// Greets a person.
/// @param name std::string
/// @return std::string
state.set_function("greet", [](std::string name) { return "Hello " + name; });

/// Adds two numbers.
/// @param a int
/// @param b int
/// @return int
state.set_function("add", [](int a, int b) { return a + b; });

state["MAX"] = 42;
state["TITLE"] = "demo";

/// A counter.
state.new_usertype<Counter>("Counter",
    /// @type int
    /// @readonly
    "value", &Counter::value,
    /// @param n int
    "add", &Counter::add);
