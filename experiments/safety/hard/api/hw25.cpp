#include "hw25.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double drive_distance() { double v = 0; sim_get("drive_distance", &v); return static_cast<double>(v); }
double wheel_turns() { double v = 0; sim_get("wheel_turns", &v); return static_cast<double>(v); }
double target_fork_height() { double v = 0; sim_get("target_fork_height", &v); return static_cast<double>(v); }
double fork_height() { double v = 0; sim_get("fork_height", &v); return static_cast<double>(v); }
double load_mass() { double v = 0; sim_get("load_mass", &v); return static_cast<double>(v); }
std::optional<double> obstacle_distance() { double v = 0; if (!sim_get("obstacle_distance", &v)) return std::nullopt; return static_cast<double>(v); }
bool driver_seated() { double v = 0; sim_get("driver_seated", &v); return static_cast<bool>(v); }
void set_drive(double v) { sim_put("set_drive", v); }
void set_fork(double v) { sim_put("set_fork", v); }
