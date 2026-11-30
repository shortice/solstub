#include <sol/sol.hpp>
#include "mem.hpp"

void register_api(sol::state& lua) {
    /// Mem of int.
    lua.new_usertype<Mem<int>>("MemInt",
        "value", &Mem<int>::value,
        "set", &Mem<int>::set,
        "kind", &Mem<int>::kind);
}
