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
bool up_pressed(void) { return get("up_pressed"); }
bool down_pressed(void) { return get("down_pressed"); }
bool something_under_bed(void) { return get("something_under_bed"); }
double bed_height(void) { return get("bed_height") * 0.001; }
double back_angle(void) { return get("back_angle") * 1; }
double target_back_angle(void) { return get("target_back_angle") * 0.017453292519943295; }
void set_bed_height_speed(double v) { sim_put("set_bed_height_speed", (double)v / 0.001); }
void set_back_speed(double v) { sim_put("set_back_speed", (double)v / 0.017453292519943295); }
