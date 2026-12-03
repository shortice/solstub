#include <sol/sol.hpp>

// A vendored registration that must never reach the stub: `vendor/**` is
// excluded, so nothing here is parsed even when scanning the project root.
void register_vendor(sol::state& lua) {
    lua.set_function("vendor_hook", [] { return 2; });
}
