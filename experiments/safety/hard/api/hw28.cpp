#include "hw28.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
std::optional<double> person_distance() { double v = 0; if (!sim_get("person_distance", &v)) return std::nullopt; return static_cast<double>(v); }
std::optional<double> person_bearing() { double v = 0; if (!sim_get("person_bearing", &v)) return std::nullopt; return static_cast<double>(v); }
bool stop_pressed() { double v = 0; sim_get("stop_pressed", &v); return static_cast<bool>(v); }
bool reset_pressed() { double v = 0; sim_get("reset_pressed", &v); return static_cast<bool>(v); }
bool bumper_pressed() { double v = 0; sim_get("bumper_pressed", &v); return static_cast<bool>(v); }
void set_follow_speed(double v) { sim_put("set_follow_speed", v); }
void set_turn(double v) { sim_put("set_turn", v); }
