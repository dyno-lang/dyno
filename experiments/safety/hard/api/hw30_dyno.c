// Dyno passes measurements in SI units.
#include <stdbool.h>
#include <stdint.h>
double sim_now(void);
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
static double get(const char *name) {
    double v = 0;
    sim_get(name, &v);
    return v;
}
double dyno_now(void) { return sim_now(); }
void dyno_sleep(double s) { sim_sleep(s); }
bool water_level(double *out) { double v; if (!sim_get("water_level", &v)) return false; *out = v * 0.001; return true; }
double steam_pressure(void) { return get("steam_pressure") * 100000.0; }
void set_boiler_heater(int64_t v) { sim_put("set_boiler_heater", (double)v); }
void set_water_feed(bool v) { sim_put("set_water_feed", (double)v); }
void set_relief(bool v) { sim_put("set_relief", (double)v); }
