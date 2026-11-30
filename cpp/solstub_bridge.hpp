// solstub_bridge.hpp -- C++ side of solstub.
//
// Include after <sol/sol.hpp> in the C++ host, call describe() after all API
// registration is done. solstub's Rust CLI converts the JSON dump to LuaLS
// stubs. The bridge reports what is actually registered in sol::state.
#pragma once

#include <cstdint>
#include <fstream>
#include <functional>
#include <map>
#include <set>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

#include <sol/sol.hpp>

namespace solstub {

struct Param {
    std::string name;
    std::string type_name = "any";
    bool optional = false;
};

struct Function {
    std::string name;
    std::vector<Param> params;
    std::string result = "any";
    std::string doc;
    bool method = false;
};

struct Field {
    std::string name;
    std::string type_name = "any";
    bool read_only = false;
    bool is_static = false;
    std::string doc;
};

struct TypeDef {
    std::string name;
    std::string doc;
    std::vector<Field> fields;
    std::vector<Function> methods;
    std::vector<Function> constructors;
    bool has_constructor = false;
};

struct Constant {
    std::string name;
    std::string type_name = "any";
    std::string value;
    std::string doc;
};

struct Api {
    std::string module = "api";
    std::vector<Function> functions;
    std::vector<TypeDef> types;
    std::vector<Constant> constants;
};

/// Optional metadata the C++ host can supply for better stubs. Lua does not
/// retain C++ parameter names or types, so hosts should fill `params` and
/// `results` for functions whose signatures matter to users.
struct Options {
    std::string module = "api";
    /// If non-empty, only these top-level globals are documented. This keeps
    /// Lua's own standard library out of the generated stubs.
    std::set<std::string> globals;
    /// If non-empty, only these constants are documented (top-level names).
    /// Dotted names address nested tables: "flags.Alpha".
    std::set<std::string> constants;
    /// If non-empty, only these usertype classes are documented.
    std::set<std::string> usertypes;
    /// Function parameters keyed by Lua name, e.g. "math.lerp".
    std::map<std::string, std::vector<Param>> params;
    /// Function result types keyed by Lua name.
    std::map<std::string, std::string> results;
    /// Documentation strings keyed by Lua name, e.g. "Counter.value".
    std::map<std::string, std::string> docs;
    /// Field types keyed by "Type.field".
    std::map<std::string, std::string> field_types;
    /// Read-only field names, e.g. "Counter.value".
    std::set<std::string> read_only;
    /// Explicit usertype method names, e.g. "Counter.add". sol2 stores both
    /// properties and methods as C functions, so hosts should list methods
    /// here when they want them emitted as callable stubs.
    std::set<std::string> usertype_methods;
};

namespace detail {

inline bool internal_key(const std::string& key) {
    if (key.empty() || key[0] == '_' || key[0] == 0x01) return true;
    return key == "class_cast" || key == "class_check" || key == "is"
        || key == "new" || key == "new_vec" || key == "get" || key == "set";
}

inline std::string lua_kind(sol::type t) {
    switch (t) {
        case sol::type::boolean: return "boolean";
        case sol::type::function: return "function";
        case sol::type::lightuserdata:
        case sol::type::userdata: return "userdata";
        case sol::type::number: return "number";
        case sol::type::string: return "string";
        case sol::type::table: return "table";
        case sol::type::thread: return "thread";
        default: return "any";
    }
}

inline std::string quote(const std::string& s) {
    std::ostringstream o;
    o << '"';
    for (unsigned char c : s) {
        switch (c) {
            case '"': o << "\\\""; break;
            case '\\': o << "\\\\"; break;
            case '\n': o << "\\n"; break;
            case '\r': o << "\\r"; break;
            case '\t': o << "\\t"; break;
            default:
                if (c < 0x20) {
                    static const char* hex = "0123456789abcdef";
                    o << "\\u00" << hex[c >> 4] << hex[c & 15];
                } else {
                    o << static_cast<char>(c);
                }
        }
    }
    o << '"';
    return o.str();
}

inline std::string doc_for(const Options& opts, const std::string& name) {
    auto it = opts.docs.find(name);
    return it == opts.docs.end() ? std::string() : it->second;
}

inline std::string result_for(const Options& opts, const std::string& name) {
    auto it = opts.results.find(name);
    return it == opts.results.end() ? std::string("any") : it->second;
}

inline std::vector<Param> params_for(const Options& opts, const std::string& name) {
    auto it = opts.params.find(name);
    if (it != opts.params.end()) return it->second;
    return {{"arg1", "any", false}};
}

inline bool already_seen(const sol::table& v, std::set<const void*>& visited) {
    lua_State* L = v.lua_state();
    v.push(L);
    const void* p = lua_topointer(L, -1);
    lua_pop(L, 1);
    if (p == nullptr) return false;
    if (visited.count(p)) return true;
    visited.insert(p);
    return false;
}

inline void walk_table(const sol::table& t, const std::string& prefix,
                       const Options& opts, Api& api,
                       std::set<const void*>& visited, bool is_root = false);

template <typename T>
inline void push_unique(std::vector<T>& items, T item) {
    for (const auto& existing : items)
        if (existing.name == item.name) return;
    items.push_back(std::move(item));
}

inline void collect_usertype(const sol::table& meta, const std::string& name,
                             const Options& opts, Api& api) {
    TypeDef type;
    type.name = name;
    type.doc = doc_for(opts, name);
    for (const auto& kv : meta) {
        if (!kv.first.is<std::string>()) continue;
        const std::string key = kv.first.as<std::string>();
        if (internal_key(key)) continue;
        const std::string full = name + "." + key;
        sol::object v = kv.second;
        if (!v.is<sol::table>()) {
            auto fit = opts.field_types.find(full);
            // Properties are C functions internally; explicit metadata marks them as fields.
            if (fit != opts.field_types.end()) {
                Field f;
                f.name = key;
                f.type_name = fit->second;
                f.read_only = opts.read_only.count(full) != 0;
                f.doc = doc_for(opts, full);
                type.fields.push_back(std::move(f));
            } else if (opts.usertype_methods.count(full)) {
                Function f;
                f.name = key;
                f.params = params_for(opts, full);
                f.result = result_for(opts, full);
                f.doc = doc_for(opts, full);
                f.method = true;
                type.methods.push_back(std::move(f));
            } else {
                // sol2 usertype properties are C functions too. Without
                // metadata we cannot tell them from methods, so document a
                // generic field rather than inventing a fake signature.
                Field f;
                f.name = key;
                f.type_name = "any";
                f.doc = doc_for(opts, full);
                type.fields.push_back(std::move(f));
            }
        }
    }
    detail::push_unique(api.types, std::move(type));
}

inline void add_constant(const std::string& name, const sol::object& v,
                         const Options& opts, Api& api) {
    Constant c;
    c.name = name;
    c.type_name = lua_kind(v.get_type());
    c.doc = doc_for(opts, name);
    if (v.is<std::string>()) {
        c.type_name = "string";
        c.value = quote(v.as<std::string>());
    } else if (v.is<bool>()) {
        c.type_name = "boolean";
        c.value = v.as<bool>() ? "true" : "false";
    } else if (v.is<lua_Integer>()) {
        c.type_name = "number";
        c.value = std::to_string(v.as<lua_Integer>());
    } else if (v.is<lua_Number>()) {
        c.type_name = "number";
        c.value = std::to_string(v.as<lua_Number>());
    } else {
        return;
    }
    detail::push_unique(api.constants, std::move(c));
}

inline void collect_constant(sol::table globals, const std::string& path,
                              const Options& opts, Api& api) {
    sol::object v;
    for (size_t start = 0;;) {
        const size_t dot = path.find('.', start);
        const std::string part = path.substr(
            start, dot == std::string::npos ? std::string::npos : dot - start);
        v = globals[part];
        if (dot == std::string::npos) break;
        if (!v.is<sol::table>()) return;
        globals = v.as<sol::table>();
        start = dot + 1;
    }
    if (v.valid()) add_constant(path, v, opts, api);
}

inline void walk_table(const sol::table& t, const std::string& prefix,
                       const Options& opts, Api& api,
                       std::set<const void*>& visited, bool is_root) {
    if (already_seen(t, visited)) return;
    for (const auto& kv : t) {
        if (!kv.first.is<std::string>()) continue;
        const std::string key = kv.first.as<std::string>();
        if (internal_key(key)) continue;
        const std::string full = prefix.empty() ? key : prefix + "." + key;
        sol::object v = kv.second;
        if (v.is<sol::function>()) {
            Function f;
            f.name = full;
            f.params = params_for(opts, full);
            f.result = result_for(opts, full);
            f.doc = doc_for(opts, full);
            detail::push_unique(api.functions, std::move(f));
        } else if (v.is<sol::table>()) {
            if (is_root && !opts.globals.empty() && !opts.globals.count(key)) continue;
            walk_table(v.as<sol::table>(), full, opts, api, visited, false);
        } else {
            if (is_root && opts.globals.count(key)) add_constant(full, v, opts, api);
        }
    }
}

} // namespace detail

inline bool describe(sol::state_view state, const std::string& path,
                     const Options& opts = {}) {
    Api api;
    api.module = opts.module;
    sol::table globals = state.globals();
    std::set<const void*> visited;
    // Mark the globals table itself as visited; nested cycles then terminate.
    globals.push(state.lua_state());
    visited.insert(lua_topointer(state.lua_state(), -1));
    lua_pop(state.lua_state(), 1);
    for (const auto& name : opts.globals) {
        sol::object v = globals[name];
        if (!v.valid()) continue;
        if (v.is<sol::function>()) {
            Function f;
            f.name = name;
            f.params = detail::params_for(opts, name);
            f.result = detail::result_for(opts, name);
            f.doc = detail::doc_for(opts, name);
            detail::push_unique(api.functions, std::move(f));
        } else if (v.is<sol::table>()) {
            detail::walk_table(v.as<sol::table>(), name, opts, api, visited, false);
        }
    }
    if (opts.globals.empty())
        detail::walk_table(globals, "", opts, api, visited, true);
    for (const auto& name : opts.constants)
        detail::collect_constant(globals, name, opts, api);
    if (!opts.usertypes.empty()) {
        lua_State* L = state.lua_state();
        for (const auto& name : opts.usertypes) {
            // sol2 stores each usertype metatable as registry["sol." + name].
            const std::string key = "sol." + name;
            lua_getfield(L, LUA_REGISTRYINDEX, key.c_str());
            if (lua_istable(L, -1)) {
                sol::table meta(L, -1);
                detail::collect_usertype(meta, name, opts, api);
            }
            lua_pop(L, 1);
        }
    }
    std::ofstream out(path);
    if (!out) return false;
    out << "{\"module\":" << detail::quote(api.module) << ",\"functions\":[";
    bool first = true;
    for (const auto& f : api.functions) {
        if (!first) out << ',';
        first = false;
        out << "{\"name\":" << detail::quote(f.name) << ",\"params\":[";
        for (size_t i = 0; i < f.params.size(); ++i) {
            if (i) out << ',';
            const auto& p = f.params[i];
            out << "{\"name\":" << detail::quote(p.name) << ",\"type\":"
                << detail::quote(p.type_name) << ",\"optional\":"
                << (p.optional ? "true" : "false") << '}';
        }
        out << "],\"result\":" << detail::quote(f.result) << ",\"doc\":"
            << detail::quote(f.doc) << ",\"method\":"
            << (f.method ? "true" : "false") << '}';
    }
    out << "],\"types\":[";
    first = true;
    for (const auto& t : api.types) {
        if (!first) out << ',';
        first = false;
        out << "{\"name\":" << detail::quote(t.name) << ",\"doc\":"
            << detail::quote(t.doc) << ",\"fields\":[";
        for (size_t i = 0; i < t.fields.size(); ++i) {
            if (i) out << ',';
            const auto& f = t.fields[i];
            out << "{\"name\":" << detail::quote(f.name) << ",\"type\":"
                << detail::quote(f.type_name) << ",\"read_only\":"
                << (f.read_only ? "true" : "false") << ",\"is_static\":"
                << (f.is_static ? "true" : "false") << ",\"doc\":"
                << detail::quote(f.doc) << '}';
        }
        out << "],\"methods\":[";
        for (size_t i = 0; i < t.methods.size(); ++i) {
            if (i) out << ',';
            const auto& f = t.methods[i];
            out << "{\"name\":" << detail::quote(f.name) << ",\"params\":[";
            for (size_t j = 0; j < f.params.size(); ++j) {
                if (j) out << ',';
                const auto& p = f.params[j];
                out << "{\"name\":" << detail::quote(p.name) << ",\"type\":"
                    << detail::quote(p.type_name) << ",\"optional\":"
                    << (p.optional ? "true" : "false") << '}';
            }
            out << "],\"result\":" << detail::quote(f.result) << ",\"doc\":"
                << detail::quote(f.doc) << ",\"method\":true}";
        }
        out << "],\"constructors\":[],\"has_constructor\":false}";
    }
    out << "],\"constants\":[";
    first = true;
    for (const auto& c : api.constants) {
        if (!first) out << ',';
        first = false;
        out << "{\"name\":" << detail::quote(c.name) << ",\"type\":"
            << detail::quote(c.type_name) << ",\"value\":"
            << detail::quote(c.value) << ",\"doc\":"
            << detail::quote(c.doc) << '}';
    }
    out << "]}";
    return out.good();
}

inline bool describe(sol::state& state, const std::string& path,
                     const Options& opts = {}) {
    return describe(static_cast<sol::state_view>(state), path, opts);
}

} // namespace solstub
