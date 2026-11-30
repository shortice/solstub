    if (!opts.usertypes.empty()) {
        lua_State* L = state.lua_state();
        for (const auto& name : opts.usertypes) {
            luaL_getmetatable(L, name.c_str()); // pushes registry["sol." + name]
            if (lua_istable(L, -1)) {
                sol::table meta(L, -1);
                detail::collect_usertype(meta, name, opts, api);
            }
            lua_pop(L, 1);
        }
    }
