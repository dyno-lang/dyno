// A ROS 2 node around the library that `dyno lib base.dy` makes.
//
//   range (std_msgs/Float64, metres)   in: how far the wall is
//   cmd   (std_msgs/Float64, m/s)      in: the speed somebody wants
//   motor (std_msgs/Float64, m/s)      out: what the motor gets
#include <chrono>
#include <memory>

#include <rclcpp/rclcpp.hpp>
#include <std_msgs/msg/float64.hpp>

#include "base.h"
#include "topics.hpp"

using namespace std::chrono_literals;
using std_msgs::msg::Float64;

int main(int argc, char **argv) {
    rclcpp::init(argc, argv);
    auto node = std::make_shared<rclcpp::Node>("base");
    open_topics(*node);

    auto cmd = node->create_subscription<Float64>("cmd", 10, [&node](const Float64 &m) {
        if (!base_go(m.data)) RCLCPP_WARN(node->get_logger(), "may not drive at %.2f m/s now", m.data);
    });

    // While the motor is on, the library wants a call at least every 50 ms.
    auto timer = node->create_wall_timer(20ms, [] { dyno_look(); });

    // One thread runs every callback. The library has to be called from the
    // thread of its first call, so no executor with several threads here.
    rclcpp::spin(node);

    dyno_stop();
    close_topics();
    rclcpp::shutdown();
    return 0;
}
