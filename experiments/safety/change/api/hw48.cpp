#include "hw48.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
std::optional<double> water_level() { double v = 0; if (!sim_get("water_level", &v)) return std::nullopt; return static_cast<double>(v); }
double steam_pressure() { double v = 0; sim_get("steam_pressure", &v); return static_cast<double>(v); }
void set_boiler_heater(int v) { sim_put("set_boiler_heater", v); }
void set_water_feed(bool v) { sim_put("set_water_feed", v); }
void set_relief(bool v) { sim_put("set_relief", v); }
