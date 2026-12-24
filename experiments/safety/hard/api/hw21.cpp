#include "hw21.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
bool heat_wanted() { double v = 0; sim_get("heat_wanted", &v); return static_cast<bool>(v); }
std::optional<double> draft() { double v = 0; if (!sim_get("draft", &v)) return std::nullopt; return static_cast<double>(v); }
bool flame_seen() { double v = 0; sim_get("flame_seen", &v); return static_cast<bool>(v); }
std::optional<double> water_temperature() { double v = 0; if (!sim_get("water_temperature", &v)) return std::nullopt; return static_cast<double>(v); }
void set_burner_fan(int v) { sim_put("set_burner_fan", v); }
void set_igniter(bool v) { sim_put("set_igniter", v); }
void set_gas(int v) { sim_put("set_gas", v); }
