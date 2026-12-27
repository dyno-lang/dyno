// `scan 2` is a range of 2 m, and `scan 2 0.4` one that was stamped 0.4 s ago.
#pragma once
#include <cstdio>
#include <istream>

#include <std_msgs/msg/header.hpp>

namespace sensor_msgs {
namespace msg {

struct Range {
    std_msgs::msg::Header header;
    float range = 0;
    void read(std::istream &in) {
        double ago = 0;
        in >> range;
        if (!(in >> ago)) ago = 0;
        header.stamp = rclcpp::Time(rclcpp::stand_in::clock() - ago);
    }
    void write(FILE *f) const { fprintf(f, "%g", range); }
};

} // namespace msg
} // namespace sensor_msgs
