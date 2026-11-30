#pragma once
#include "widget.hpp"
#include <string>

/// Makes a widget with a label.
Widget make_widget(const std::string& label);

/// Describes a widget.
std::string describe_widget(const Widget& widget);
