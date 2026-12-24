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
bool ph(double *out) { double v; if (!sim_get("ph", &v)) return false; *out = v; return true; }
double acid_given(void) { return get("acid_given") * 1e-06; }
double stirrer_speed(void) { return get("stirrer_speed") * 0.10471975511965977; }
double water_depth(void) { return get("water_depth") * 0.001; }
void set_acid(double v) { sim_put("set_acid", (double)v / 1e-06); }
void set_stirrer(int64_t v) { sim_put("set_stirrer", (double)v); }
