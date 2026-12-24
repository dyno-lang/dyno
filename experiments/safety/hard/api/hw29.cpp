#include "hw29.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double target_joint_angle() { double v = 0; sim_get("target_joint_angle", &v); return static_cast<double>(v); }
double target_time() { double v = 0; sim_get("target_time", &v); return static_cast<double>(v); }
double joint_angle() { double v = 0; sim_get("joint_angle", &v); return static_cast<double>(v); }
double joint_torque() { double v = 0; sim_get("joint_torque", &v); return static_cast<double>(v); }
std::optional<double> motor_temperature() { double v = 0; if (!sim_get("motor_temperature", &v)) return std::nullopt; return static_cast<double>(v); }
void set_joint_speed(double v) { sim_put("set_joint_speed", v); }
