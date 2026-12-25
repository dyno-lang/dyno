// What base.dy takes from C: its sensor and its motor. Here both are topics.
#include "topics.hpp"

#include <std_msgs/msg/float64.hpp>

#include "base.h"

using std_msgs::msg::Float64;

static rclcpp::Subscription<Float64>::SharedPtr range_topic;
static rclcpp::Publisher<Float64>::SharedPtr motor_topic;

// The callback and the library run on the one thread that spins, so these need
// no lock.
static double last_range;
static bool range_is_new;

// Gives every message once. The library keeps a reading for as long as `fresh`
// says. If this gave the last message again each time it is asked, the library
// would take it for a new reading, and a topic that has gone quiet would never
// look quiet.
bool range_ahead(double *out) {
    if (!range_is_new) return false;
    range_is_new = false;
    *out = last_range;
    return true;
}

void drive(double v) {
    // the library also calls this when the process ends, and the topic may be gone by then
    if (!motor_topic) return;
    Float64 m;
    m.data = v;
    motor_topic->publish(m);
}

void open_topics(rclcpp::Node &node) {
    range_topic = node.create_subscription<Float64>("range", 10, [](const Float64 &m) {
        last_range = m.data;
        range_is_new = true;
    });
    motor_topic = node.create_publisher<Float64>("motor", 10);
}

void close_topics() {
    range_topic.reset();
    motor_topic.reset();
}
