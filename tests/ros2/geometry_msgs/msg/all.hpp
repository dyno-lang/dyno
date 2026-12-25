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

struct Quaternion {
    double x = 0, y = 0, z = 0, w = 1;
};

struct Transform {
    Vector3 translation;
    Quaternion rotation;
    void read(std::istream &in) { in >> translation.x >> translation.y >> translation.z >> rotation.x >> rotation.y >> rotation.z >> rotation.w; }
    void write(FILE *f) const { fprintf(f, "%g %g %g %g %g %g %g", translation.x, translation.y, translation.z, rotation.x, rotation.y, rotation.z, rotation.w); }
};

} // namespace msg
} // namespace geometry_msgs
