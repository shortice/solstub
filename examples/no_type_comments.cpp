// Only descriptive comments. All types are inferred from C++ code.
#include <sol/sol.hpp>
#include <string>

struct Counter {
    int value = 0;
    void add(int n) { value += n; }
};

/// Greets a person by name.
/// Returns the greeting string.
std::string greet(std::string name) { return "Hello " + name; }

void register_api(sol::state& lua) {
    lua.set_function("greet", &greet);

    /// Doubles a number.
    lua.set_function("double", [](int x) { return x * 2; });

    /// A simple counter.
    lua.new_usertype<Counter>("Counter",
        "value", &Counter::value,
        "add", &Counter::add);
}
