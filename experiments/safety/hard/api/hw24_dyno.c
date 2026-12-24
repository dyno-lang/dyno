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
double drop_position(void) { return get("drop_position") * 0.01; }
double arm_position(void) { return get("arm_position") * 0.001; }
double arm_height(void) { return get("arm_height") * 0.001; }
bool vacuum(double *out) { double v; if (!sim_get("vacuum", &v)) return false; *out = v * 1000.0; return true; }
void set_vacuum_pump(bool v) { sim_put("set_vacuum_pump", (double)v); }
void set_vent(bool v) { sim_put("set_vent", (double)v); }
void set_arm_lift(double v) { sim_put("set_arm_lift", (double)v / 0.001); }
void set_arm_slide(double v) { sim_put("set_arm_slide", (double)v / 0.001); }
