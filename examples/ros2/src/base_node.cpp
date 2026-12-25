// A ROS 2 node around the library that `dyno lib base.dy` makes.
//
//   range (std_msgs/Float64, metres)   in: how far the wall is
//   cmd   (std_msgs/Float64, m/s)      in: the speed somebody wants
//   motor (std_msgs/Float64, m/s)      out: what the motor gets
//
// The library runs on a thread of its own, and everything that goes through
// ROS on the thread that spins. A call into ROS can take longer than the
// library waits for its next call, and then the library ends the process.
#include <atomic>
#include <chrono>
#include <memory>
#include <thread>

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

    // the last command, and how many have come
    std::atomic<double> wanted{0};
    std::atomic<unsigned> commands{0};
    auto cmd = node->create_subscription<Float64>("cmd", 10, [&](const Float64 &m) {
        wanted = m.data;
        commands++;
    });
    auto timer = node->create_wall_timer(10ms, publish_motor);

    // Every call into the library is made on this thread. While the motor is
    // on, the library wants one at least every 50 ms.
    std::thread rules([&] {
        unsigned taken = 0;
        while (rclcpp::ok()) {
            unsigned n = commands;
            if (n == taken) {
                dyno_look();
            } else {
                taken = n;
                double v = wanted;
                if (!base_go(v)) RCLCPP_WARN(node->get_logger(), "may not drive at %.2f m/s now", v);
            }
            std::this_thread::sleep_for(10ms);
        }
        dyno_stop();
    });

    rclcpp::spin(node);
    rules.join();
    close_topics();
    rclcpp::shutdown();
    return 0;
}
