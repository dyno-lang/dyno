#pragma once
#include <cstdio>
#include <istream>

namespace geometry_msgs {
namespace msg {

struct Point {
    double x = 0, y = 0, z = 0;
    void read(std::istream &in) { in >> x >> y >> z; }
    void write(FILE *f) const { fprintf(f, "%g %g %g", x, y, z); }
};
using Vector3 = Point;

} // namespace msg
} // namespace geometry_msgs
