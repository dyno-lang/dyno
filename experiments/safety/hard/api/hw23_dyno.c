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
double hole_depth(void) { return get("hole_depth") * 0.01; }
double drill_depth(void) { return get("drill_depth") * 0.001; }
double spindle_speed(void) { return get("spindle_speed") * 0.10471975511965977; }
double drill_current(void) { return get("drill_current") * 0.001; }
double coolant_flow(void) { return get("coolant_flow") * 1e-06; }
void set_spindle(double v) { sim_put("set_spindle", (double)v / 0.10471975511965977); }
void set_feed(double v) { sim_put("set_feed", (double)v / 0.001); }
void set_coolant(bool v) { sim_put("set_coolant", (double)v); }
