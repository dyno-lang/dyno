#include "hw45.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
std::optional<double> ph() { double v = 0; if (!sim_get("ph", &v)) return std::nullopt; return static_cast<double>(v); }
double acid_given() { double v = 0; sim_get("acid_given", &v); return static_cast<double>(v); }
double stirrer_speed() { double v = 0; sim_get("stirrer_speed", &v); return static_cast<double>(v); }
double water_depth() { double v = 0; sim_get("water_depth", &v); return static_cast<double>(v); }
void set_acid(double v) { sim_put("set_acid", v); }
void set_stirrer(int v) { sim_put("set_stirrer", v); }
