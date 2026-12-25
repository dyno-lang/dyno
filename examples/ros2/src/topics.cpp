// What base.dy takes from C: its sensor and its motor. Here both are topics.
// The library calls these on its own thread, and the topics live on the thread
// that spins, so what goes from one to the other is a number and a count.
#include "topics.hpp"

#include <atomic>

#include <std_msgs/msg/float64.hpp>

#include "base.h"

using std_msgs::msg::Float64;

static rclcpp::Subscription<Float64>::SharedPtr range_topic;
static rclcpp::Publisher<Float64>::SharedPtr motor_topic;

static std::atomic<double> last_range;
static std::atomic<unsigned> ranges; // how many messages have come
static unsigned given;               // only the library's thread

// Gives every message once. The library keeps a reading for as long as `fresh`
// says. If this gave the last message again each time it is asked, the library
// would take it for a new reading, and a topic that has gone quiet would never
// look quiet.
bool range_ahead(double *out) {
    unsigned n = ranges;
    if (n == given) return false;
    given = n;
    *out = last_range;
    return true;
}

static std::atomic<double> motor_gets;
static std::atomic<unsigned> motor_changes, motor_sent;

// The library also calls this from a signal handler when the process is told
// to end, where nothing may be published. So it only keeps the value.
void drive(double v) {
    motor_gets = v;
    motor_changes++;
}

void publish_motor() {
    unsigned n = motor_changes, sent = motor_sent;
    if (n == sent || !motor_topic) return;
    if (!motor_sent.compare_exchange_strong(sent, n)) return; // another thread has it
    Float64 m;
    m.data = motor_gets;
    motor_topic->publish(m);
}

void open_topics(rclcpp::Node &node) {
    range_topic = node.create_subscription<Float64>("range", 10, [](const Float64 &m) {
        last_range = m.data;
        ranges++;
    });
    motor_topic = node.create_publisher<Float64>("motor", 10);
    // At Ctrl+C the library gives the motor its `off` value, and then ROS shuts
    // down. This is the last moment at which that value can still go out.
    node.get_node_base_interface()->get_context()->add_pre_shutdown_callback(publish_motor);
}

void close_topics() {
    range_topic.reset();
    motor_topic.reset();
}
