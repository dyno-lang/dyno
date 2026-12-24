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
bool person_distance(double *out) { double v; if (!sim_get("person_distance", &v)) return false; *out = v * 0.01; return true; }
bool person_bearing(double *out) { double v; if (!sim_get("person_bearing", &v)) return false; *out = v * 1; return true; }
bool stop_pressed(void) { return get("stop_pressed"); }
bool reset_pressed(void) { return get("reset_pressed"); }
bool bumper_pressed(void) { return get("bumper_pressed"); }
void set_follow_speed(double v) { sim_put("set_follow_speed", (double)v / 1); }
void set_turn(double v) { sim_put("set_turn", (double)v / 0.017453292519943295); }
