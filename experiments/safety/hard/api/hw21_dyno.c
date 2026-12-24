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
bool heat_wanted(void) { return get("heat_wanted"); }
bool draft(double *out) { double v; if (!sim_get("draft", &v)) return false; *out = v * 1; return true; }
bool flame_seen(void) { return get("flame_seen"); }
bool water_temperature(double *out) { double v; if (!sim_get("water_temperature", &v)) return false; *out = v; return true; }
void set_burner_fan(int64_t v) { sim_put("set_burner_fan", (double)v); }
void set_igniter(bool v) { sim_put("set_igniter", (double)v); }
void set_gas(int64_t v) { sim_put("set_gas", (double)v); }
