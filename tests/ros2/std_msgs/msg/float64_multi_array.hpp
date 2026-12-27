#pragma once
#include <cstdio>
#include <istream>
#include <vector>

namespace std_msgs {
namespace msg {

struct Float64MultiArray {
    std::vector<double> data;
    void read(std::istream &in) {
        for (double v; in >> v;) data.push_back(v);
    }
    void write(FILE *f) const {
        for (size_t i = 0; i < data.size(); i++) fprintf(f, "%s%g", i ? " " : "", data[i]);
    }
};

} // namespace msg
} // namespace std_msgs
