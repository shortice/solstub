#pragma once
#include <string>

template <typename T>
struct Mem {
    T value;
    void set(T v) { value = v; }
    static std::string kind() { return "mem"; }
};

using MemInt = Mem<int>;
