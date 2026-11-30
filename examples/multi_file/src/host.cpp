#include <sol/sol.hpp>
#include "helpers.hpp"

void register_api(sol::state& lua) {
    /// Create a widget.
    lua.set_function("make_widget", &make_widget);
    /// Describe a widget.
    lua.set_function("describe_widget", &describe_widget);

    /// A GUI widget.
    lua.new_usertype<Widget>("Widget",
        "label", &Widget::label,
        "width", &Widget::width,
        "rename", &Widget::rename);
}
