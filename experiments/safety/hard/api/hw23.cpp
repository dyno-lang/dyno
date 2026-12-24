#include "hw23.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double hole_depth() { double v = 0; sim_get("hole_depth", &v); return static_cast<double>(v); }
double drill_depth() { double v = 0; sim_get("drill_depth", &v); return static_cast<double>(v); }
double spindle_speed() { double v = 0; sim_get("spindle_speed", &v); return static_cast<double>(v); }
double drill_current() { double v = 0; sim_get("drill_current", &v); return static_cast<double>(v); }
double coolant_flow() { double v = 0; sim_get("coolant_flow", &v); return static_cast<double>(v); }
void set_spindle(double v) { sim_put("set_spindle", v); }
void set_feed(double v) { sim_put("set_feed", v); }
void set_coolant(bool v) { sim_put("set_coolant", v); }
