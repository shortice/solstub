#include "helpers.hpp"

Widget make_widget(const std::string& label) {
    Widget w;
    w.label = label;
    return w;
}

std::string describe_widget(const Widget& widget) {
    return widget.label + ":" + std::to_string(widget.width);
}
