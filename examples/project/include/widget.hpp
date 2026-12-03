#pragma once
#include <string>

struct Widget {
    /// Current label.
    std::string label;
    /// Width in pixels.
    int width = 0;
    /// Renames the widget.
    void rename(const std::string& name) { label = name; }
};
