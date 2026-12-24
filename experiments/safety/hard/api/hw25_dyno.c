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
double drive_distance(void) { return get("drive_distance") * 1; }
double wheel_turns(void) { return get("wheel_turns") * 6.283185307179586; }
double target_fork_height(void) { return get("target_fork_height") * 0.01; }
double fork_height(void) { return get("fork_height") * 0.001; }
double load_mass(void) { return get("load_mass") * 1; }
bool obstacle_distance(double *out) { double v; if (!sim_get("obstacle_distance", &v)) return false; *out = v * 0.01; return true; }
bool driver_seated(void) { return get("driver_seated"); }
void set_drive(double v) { sim_put("set_drive", (double)v / 1); }
void set_fork(double v) { sim_put("set_fork", (double)v / 0.001); }
