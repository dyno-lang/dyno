#include "hw43.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double drop_position() { double v = 0; sim_get("drop_position", &v); return static_cast<double>(v); }
double arm_position() { double v = 0; sim_get("arm_position", &v); return static_cast<double>(v); }
double arm_height() { double v = 0; sim_get("arm_height", &v); return static_cast<double>(v); }
std::optional<double> vacuum() { double v = 0; if (!sim_get("vacuum", &v)) return std::nullopt; return static_cast<double>(v); }
void set_vacuum_pump(bool v) { sim_put("set_vacuum_pump", v); }
void set_vent(bool v) { sim_put("set_vent", v); }
void set_arm_lift(double v) { sim_put("set_arm_lift", v); }
void set_arm_slide(double v) { sim_put("set_arm_slide", v); }
