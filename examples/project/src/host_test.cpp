#include <sol/sol.hpp>
#include "helpers.hpp"

// A registration that must never reach the stub: the `exclude` regex
// `re:.*_test\.cpp$` drops this file even though `src/**/*.cpp` includes it.
void register_test_hooks(sol::state& lua) {
    lua.set_function("test_only_hook", [] { return 1; });
}
