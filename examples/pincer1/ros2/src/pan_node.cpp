// A ROS 2 node that turns the pan joint of Pincer1's arm with the library that
// `dyno lib pan.dy` makes. It talks to the robot's own controller: small moves
// go out on /servo_controller, and where the servo really is comes from the
// service of the board that drives it.
//
//   ros2 run dyno_pincer1 pan_node              a quarter radian to each side and back
//   ros2 run dyno_pincer1 pan_node 0.6 0        goals in radians, 0 is straight ahead
//
// The library runs on a thread of its own, and everything that goes through
// ROS on the thread that spins. On this robot a call into ROS was seen to take
// 300 ms now and then. On one thread that is a library that wasn't called for
// longer than a tenth of a second, and it ends the process.
//
// With PAN_LOOK_ONLY set, nothing is sent to the servo. PAN_TRACE=file writes a
// line for every reading and every beat. PAN_HANG=rules or PAN_HANG=ros makes
// that thread hang after 0.8 s, to try what happens then.
#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <memory>
#include <thread>
#include <vector>

#include <unistd.h>

#include <rclcpp/rclcpp.hpp>
#include <ros_robot_controller_msgs/srv/get_bus_servo_state.hpp>
#include <servo_controller_msgs/msg/servo_state_list.hpp>
#include <servo_controller_msgs/msg/servos_position.hpp>

#include "pan.h"

using namespace std::chrono_literals;
using ros_robot_controller_msgs::srv::GetBusServoState;
using servo_controller_msgs::msg::ServoStateList;
using servo_controller_msgs::msg::ServosPosition;

static const int SERVO = 19;           // the pan joint
static const double ZERO = 500.0;      // counts where the arm looks straight ahead
static const double PER_RAD = 238.732; // counts in a radian: a thousand over 240 degrees
static const double BEAT = 0.1;        // seconds from one small move to the next
static const double FAR = 130.0;       // counts the joint may ever get from where it started, whatever Dyno says
static const double STEP = 30.0;       // counts it may be sent in one beat, whatever Dyno says
static const double HELD = 30.0;       // counts: stopped this far from where it was sent, something holds it

// What the two threads share.
static std::atomic<double> speed;               // rad/s, what the library sent last
static std::atomic<double> real_at, behind_by;  // counts
static std::atomic<int> reading, lag;           // count up with every answer of the board, and with every beat
static int given_angle, given_lag;              // only the library's thread

static double now() {
    return std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count();
}

static double degrees() { return (real_at - ZERO) / PER_RAD * 57.29578; }

// The library asks these often. Each answer of the board is given once, so a
// board that has gone quiet looks quiet.
bool pan_angle(double *out) {
    int r = reading;
    if (r == given_angle) return false;
    given_angle = r;
    *out = (real_at - ZERO) / PER_RAD;
    return true;
}

bool pan_behind(double *out) {
    int r = lag;
    if (r == given_lag) return false;
    given_lag = r;
    *out = behind_by / PER_RAD;
    return true;
}

// The library also calls this from a signal handler when the process dies, so
// it only keeps the speed. The beat on the other thread turns it into moves.
void pan_speed(double v) { speed = v; }

int main(int argc, char **argv) {
    auto mine = rclcpp::init_and_remove_ros_arguments(argc, argv);
    auto node = std::make_shared<rclcpp::Node>("dyno_pan");
    auto say = node->get_logger();
    bool look_only = std::getenv("PAN_LOOK_ONLY") != nullptr;
    const char *hang = std::getenv("PAN_HANG") ? std::getenv("PAN_HANG") : "";
    FILE *trace = std::getenv("PAN_TRACE") ? std::fopen(std::getenv("PAN_TRACE"), "w") : nullptr;
    if (trace) setvbuf(trace, nullptr, _IOLBF, 0);

    auto out = node->create_publisher<ServosPosition>("/servo_controller", 10);
    auto board = node->create_client<GetBusServoState>("/ros_robot_controller/bus_servo/get_state");
    if (!board->wait_for_service(5s)) {
        RCLCPP_ERROR(say, "the board's service isn't there");
        return 2;
    }

    // The controller says back the last place each servo was sent to.
    double told = -1;
    auto back = node->create_subscription<ServoStateList>("/controller_manager/servo_states", 10, [&](const ServoStateList &m) {
        for (auto &one : m.servo_state)
            if (one.id == SERVO) told = one.position;
    });

    double read_at = 0, asked_at = 0, slowest = 0;
    bool waiting = false;
    auto ask = [&] {
        auto q = std::make_shared<GetBusServoState::Request>();
        q->cmd.resize(1);
        q->cmd[0].id = SERVO;
        q->cmd[0].get_position = 1; // only this: asking the board for more ends its driver
        waiting = true;
        asked_at = now();
        board->async_send_request(q, [&](rclcpp::Client<GetBusServoState>::SharedFuture f) {
            waiting = false;
            auto r = f.get();
            if (!r->success || r->state.empty() || r->state[0].position.empty()) return;
            real_at = r->state[0].position[0];
            read_at = now();
            reading++;
            if (trace) std::fprintf(trace, "read %.3f at=%.0f took=%.0fms\n", read_at, real_at.load(), (read_at - asked_at) * 1e3);
        });
        double took = now() - asked_at;
        if (took > slowest) slowest = took;
        if (trace && took > 0.04) std::fprintf(trace, "slow %.3f asking took %.0fms\n", now(), took * 1e3);
    };

    // Nothing moves before it is known where the servo is. The first question
    // can get lost while the two nodes are still finding each other, so it is
    // asked again.
    for (double end = now() + 5; !reading && rclcpp::ok() && now() < end;) {
        if (!waiting || now() - asked_at > 0.5) ask();
        rclcpp::spin_some(node);
    }
    if (!reading) {
        RCLCPP_ERROR(say, "the board doesn't say where the pan servo is");
        return 2;
    }
    double began_at = real_at, target = real_at, sent_to = real_at;
    lag = 1; // it was sent nowhere yet, so it is not behind
    RCLCPP_INFO(say, "the pan servo is at %.0f counts%s", began_at, look_only ? ", and nothing will be sent to it" : "");

    auto go_to = [&](double aim) {
        sent_to = aim;
        if (look_only) return;
        ServosPosition m;
        m.duration = BEAT;
        m.position_unit = "pulse";
        m.position.resize(1);
        m.position[0].id = SERVO;
        m.position[0].position = static_cast<float>(aim);
        out->publish(m);
    };

    // What a node publishes before the robot's nodes have found it is lost, and
    // the servo would look blocked. So the servo is first told to stay where it
    // is, until the controller says that back. A count next to where it is, if
    // that is what the controller says already: the servo doesn't move for one.
    if (!look_only) {
        double t0 = now(), sent = 0;
        for (double end = t0 + 5; told < 0 && rclcpp::ok() && now() < end;) rclcpp::spin_some(node);
        double stay = std::round(real_at);
        if (told == stay) stay += 1;
        for (double end = now() + 5; told != stay && rclcpp::ok() && now() < end;) {
            if (now() - sent > 0.1) {
                go_to(stay);
                sent = now();
            }
            rclcpp::spin_some(node);
        }
        if (told != stay) {
            RCLCPP_ERROR(say, "the controller doesn't take what this node sends");
            return 2;
        }
        target = stay;
        RCLCPP_INFO(say, "the controller heard this node after %.0f ms", (now() - t0) * 1e3);
    }

    // ---- the thread that spins: the beat, and the questions to the board ----
    double last = now(), hang_at = now() + 0.8;
    auto beat = node->create_wall_timer(100ms, [&] {
        double t = now(), v = speed;
        if (!std::strcmp(hang, "ros") && t > hang_at) {
            RCLCPP_INFO(say, "the thread that spins hangs now, at %.1f degrees", degrees());
            for (;;) pause();
        }
        if (v != 0) {
            double step = v * PER_RAD * (t - last), aim = target;
            if (std::fabs(step) > STEP) step = step > 0 ? STEP : -STEP;
            aim += step;
            if (std::fabs(aim - began_at) > FAR) aim = began_at + (aim > began_at ? FAR : -FAR);
            target = aim;
            if (std::round(aim) != sent_to) go_to(std::round(aim));
        } else if (std::fabs(sent_to - real_at) > HELD && t - read_at < 0.3) {
            // stopped far from where it was sent: it stays where it got to
            target = real_at;
            go_to(std::round(real_at));
        }
        last = t;
        behind_by = std::fabs(sent_to - real_at);
        lag++;
        if (trace) std::fprintf(trace, "beat %.3f speed=%.3f sent=%.0f at=%.0f age=%.0fms told=%.0f\n", t, v, sent_to, real_at.load(), (t - read_at) * 1e3, told);
        // one question at a time, and again when no answer came for three beats
        if (!waiting || t - asked_at > 0.3) ask();
    });

    // ---- the library's thread: every call into it is made here ----
    std::vector<double> goals;
    for (size_t i = 1; i < mine.size(); i++) goals.push_back(std::atof(mine[i].c_str()));
    if (goals.empty()) {
        double home = (began_at - ZERO) / PER_RAD;
        goals = {home + 0.25, home - 0.25, home};
    }
    std::atomic<bool> leave{false}, spun_out{false}, interrupted{false};
    int code = 0;
    double longest = 0;
    std::thread rules([&] {
        static const char *ends[] = {"there", "on the way", "refused", "no reading", "late"};
        double looked = now(), since = now();
        auto next_turn = std::chrono::steady_clock::now();
        size_t next = 0;
        while (next < goals.size() && !leave) {
            double t = now();
            if (t - looked > longest) longest = t - looked;
            looked = t;
            if (!std::strcmp(hang, "rules") && t > hang_at) {
                RCLCPP_INFO(say, "the library's thread hangs now, at %.1f degrees", degrees());
                for (;;) pause();
            }
            int how = static_cast<int>(pan_toward(goals[next]));
            if (how == 1 && t - since > 8) {
                pan_stay();
                how = 4;
            }
            if (how != 1) {
                // Ctrl+C turns the motor off first, and ROS hears of it a moment later
                if (how != 0) std::this_thread::sleep_for(50ms);
                if (!rclcpp::ok()) break;
                RCLCPP_INFO(say, "goal %.2f rad: %s, at %.1f degrees", goals[next], ends[how], degrees());
                if (how != 0) {
                    code = 1;
                    break;
                }
                next++;
                // a rest between two goals. The library still wants its calls.
                for (double until = now() + 0.5; now() < until && !leave;) {
                    dyno_look();
                    std::this_thread::sleep_for(20ms);
                }
                since = looked = now();
                next_turn = std::chrono::steady_clock::now();
            }
            next_turn += 20ms;
            std::this_thread::sleep_until(next_turn);
        }
        interrupted = next < goals.size() && code == 0;
        dyno_stop();
        rclcpp::shutdown();
        // if the other thread hangs, the process still has to end
        for (double until = now() + 2; now() < until && !spun_out;) std::this_thread::sleep_for(20ms);
        if (!spun_out) {
            std::printf("the thread that spins never came back. The motor is off, and the process ends here\n");
            std::fflush(stdout);
            std::_Exit(3);
        }
    });

    rclcpp::spin(node); // until the library's thread is done, or Ctrl+C
    spun_out = true;
    leave = true;
    rules.join();

    if (interrupted) {
        std::printf("interrupted at %.1f degrees, with the motor off\n", degrees());
        code = 130;
    }
    std::printf("ended at %.0f counts. The longest time between two calls of the library was %.1f ms, and the slowest question to the board took %.1f ms to send\n",
                real_at.load(), longest * 1e3, slowest * 1e3);
    if (trace) std::fclose(trace);
    return code;
}
