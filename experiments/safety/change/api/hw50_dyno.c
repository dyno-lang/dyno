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
double seam_length(void) { return get("seam_length") * 0.01; }
double torch_position(void) { return get("torch_position") * 0.001; }
double gas_flow(void) { return get("gas_flow") * 1.6666666666666667e-05; }
bool arc_burning(void) { return get("arc_burning"); }
bool curtain_closed(void) { return get("curtain_closed"); }
void set_torch(bool v) { sim_put("set_torch", (double)v); }
void set_gas_valve(bool v) { sim_put("set_gas_valve", (double)v); }
void set_torch_speed(double v) { sim_put("set_torch_speed", (double)v / 0.001); }
