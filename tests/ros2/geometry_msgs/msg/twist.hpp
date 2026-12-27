#pragma once
#include "all.hpp"

namespace geometry_msgs {
namespace msg {

struct Twist {
    Vector3 linear, angular;
    void read(std::istream &in) { in >> linear.x >> linear.y >> linear.z >> angular.x >> angular.y >> angular.z; }
    void write(FILE *f) const { fprintf(f, "%g %g %g %g %g %g", linear.x, linear.y, linear.z, angular.x, angular.y, angular.z); }
};

} // namespace msg
} // namespace geometry_msgs
