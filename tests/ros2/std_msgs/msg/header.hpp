#pragma once
#include <string>

#include <rclcpp/rclcpp.hpp>

namespace std_msgs {
namespace msg {

struct Header {
    builtin_interfaces::msg::Time stamp;
    std::string frame_id;
};

} // namespace msg
} // namespace std_msgs
