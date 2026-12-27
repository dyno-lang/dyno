// A stand-in for rclcpp, to try a node where there is no ROS. A topic is a
// line of text: `range_ahead 2.0` on stdin is a message that comes in, and what
// the node publishes is printed in the same way. `listeners 2` on stdin says
// how many listen to each topic of the node. A parameter is given as ROS takes
// it: `--ros-args -p name:=value`.
#pragma once
#include <poll.h>
#include <unistd.h>

#include <atomic>
#include <chrono>
#include <csignal>
#include <cstdio>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <sstream>
#include <string>
#include <vector>
#include <thread>

namespace builtin_interfaces {
namespace msg {
struct Time {
    int32_t sec = 0;
    uint32_t nanosec = 0;
};
} // namespace msg
} // namespace builtin_interfaces

namespace rclcpp {

struct Duration {
    double s;
    double seconds() const { return s; }
};
struct Time {
    double t = 0;
    Time() = default;
    explicit Time(double t) : t(t) {}
    Time(const builtin_interfaces::msg::Time &m) : t(m.sec + m.nanosec * 1e-9) {}
    operator builtin_interfaces::msg::Time() const {
        builtin_interfaces::msg::Time m;
        m.sec = (int32_t)t;
        m.nanosec = (uint32_t)((t - (double)m.sec) * 1e9);
        return m;
    }
    Duration operator-(const Time &o) const { return {t - o.t}; }
};

namespace stand_in {
inline bool frozen = false;
inline double clock() { return frozen ? 1000.0 : std::chrono::duration<double>(std::chrono::system_clock::now().time_since_epoch()).count(); }
inline std::atomic<bool> running{false}, over{false};
inline std::atomic<bool> told{false}; // to end, by Ctrl+C
inline std::atomic<size_t> listeners{1};
inline std::vector<std::function<void()>> before_shutdown, timers;
inline std::map<std::string, std::function<void(std::istream &)>> topics;
inline std::mutex out;
inline std::map<std::string, std::string> given; // the parameters from the command line
} // namespace stand_in

inline bool ok() { return stand_in::running; }

inline void init(int argc, char **argv) {
    for (int i = 1; i + 1 < argc; i++) {
        std::string a = argv[i + 1];
        if (std::string(argv[i]) == "-p" && a.find(":=") != std::string::npos) stand_in::given[a.substr(0, a.find(":="))] = a.substr(a.find(":=") + 2);
    }
    stand_in::frozen = stand_in::given.count("freeze_clock");
    stand_in::running = true;
    struct sigaction a = {};
    a.sa_handler = [](int) { stand_in::told = true; };
    sigaction(SIGINT, &a, nullptr);
    sigaction(SIGTERM, &a, nullptr);
}

inline void shutdown() {
    if (stand_in::over.exchange(true)) return;
    for (auto &f : stand_in::before_shutdown) f();
    stand_in::running = false;
}

struct QoS {
    QoS(int) {}
};
struct SensorDataQoS : QoS {
    SensorDataQoS() : QoS(5) {}
};

template <class M>
struct Publisher {
    using SharedPtr = std::shared_ptr<Publisher>;
    std::string topic;
    size_t get_subscription_count() const { return stand_in::listeners; }
    void publish(const M &m) {
        static std::atomic<bool> first{true};
        auto delay = stand_in::given.find("slow_ms");
        if (delay != stand_in::given.end()) {
            bool initial = first.exchange(false);
            if (initial) {
                puts("publishing");
                fflush(stdout);
            }
            if (initial || stand_in::given.count("slow_all")) std::this_thread::sleep_for(std::chrono::milliseconds(std::stoi(delay->second)));
        }
        std::lock_guard<std::mutex> hold(stand_in::out);
        printf("%s ", topic.c_str());
        m.write(stdout);
        printf("\n");
        fflush(stdout);
    }
};

struct Context {
    void add_pre_shutdown_callback(std::function<void()> f) { stand_in::before_shutdown.push_back(f); }
};
struct NodeBase {
    std::shared_ptr<Context> get_context() { return std::make_shared<Context>(); }
};
struct Logger {};

struct Node {
    explicit Node(const std::string &) {}
    template <class M, class F>
    std::shared_ptr<int> create_subscription(const std::string &topic, const QoS &, F f) {
        stand_in::topics[topic] = [f](std::istream &in) {
            M m;
            m.read(in);
            f(m);
        };
        return std::make_shared<int>(0);
    }
    template <class M>
    typename Publisher<M>::SharedPtr create_publisher(const std::string &topic, const QoS &) {
        auto p = std::make_shared<Publisher<M>>();
        p->topic = topic;
        return p;
    }
    template <class D, class F>
    std::shared_ptr<int> create_wall_timer(D, F f) {
        stand_in::timers.push_back(f);
        return std::make_shared<int>(0);
    }
    NodeBase *get_node_base_interface() {
        static NodeBase base;
        return &base;
    }
    Logger get_logger() { return {}; }
    Time now() { return Time(stand_in::clock()); }
    template <class T>
    T declare_parameter(const std::string &name, const T &start) {
        if (!stand_in::given.count(name)) return start;
        T v{};
        std::istringstream in(stand_in::given[name]);
        if constexpr (std::is_same_v<T, std::string>) {
            v = in.str();
        } else {
            in >> std::boolalpha >> v;
        }
        return v;
    }
};

inline void spin(std::shared_ptr<Node>) {
    // As in ROS, shutdown can run while the executor is publishing.
    std::thread signals([] {
        while (ok() && !stand_in::told) usleep(1000);
        if (stand_in::told) shutdown();
    });
    std::string kept;
    int in = 0;
    while (ok()) {
        for (auto &t : stand_in::timers) t();
        pollfd p = {in, POLLIN, 0};
        if (poll(&p, 1, 2) <= 0) {
            if (in < 0) usleep(2000);
            continue;
        }
        char buf[4096];
        ssize_t n = read(in, buf, sizeof buf);
        if (n <= 0) {
            in = -1; // nobody talks to the node any more
            continue;
        }
        kept.append(buf, n);
        for (size_t end; (end = kept.find('\n')) != std::string::npos; kept.erase(0, end + 1)) {
            std::istringstream line(kept.substr(0, end));
            std::string topic;
            line >> topic;
            if (topic == "listeners") {
                size_t n;
                line >> n;
                stand_in::listeners = n;
            } else if (stand_in::topics.count(topic)) {
                stand_in::topics[topic](line);
            }
        }
    }
    signals.join();
}

} // namespace rclcpp

#define RCLCPP_WARN(logger, ...) (fprintf(stderr, __VA_ARGS__), fputc('\n', stderr))
#define RCLCPP_FATAL(logger, ...) (fprintf(stderr, __VA_ARGS__), fputc('\n', stderr))
