// The messages of std_msgs that a node made by `dyno ros2` uses, as text.
#pragma once
#include <cstdint>
#include <cstdio>
#include <istream>

namespace std_msgs {
namespace msg {

template <class T>
struct Number {
    T data = T();
    void read(std::istream &in) {
        double v = 0;
        in >> v;
        data = (T)v;
    }
    void write(FILE *f) const { fprintf(f, "%g", (double)data); }
};
using Float64 = Number<double>;
using Float32 = Number<float>;
using Bool = Number<bool>;
using Int32 = Number<int32_t>;
using Int64 = Number<int64_t>;

struct Empty {
    void read(std::istream &) {}
    void write(FILE *) const {}
};

} // namespace msg
} // namespace std_msgs
