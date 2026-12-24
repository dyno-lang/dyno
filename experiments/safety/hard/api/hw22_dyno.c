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
double wanted_rotor_speed(void) { return get("wanted_rotor_speed") * 6.283185307179586; }
double rotor_speed(void) { return get("rotor_speed") * 0.10471975511965977; }
double vibration(void) { return get("vibration") * 0.001; }
bool lid_closed(void) { return get("lid_closed"); }
bool lid_locked(void) { return get("lid_locked"); }
void set_rotor(double v) { sim_put("set_rotor", (double)v / 0.10471975511965977); }
void set_lid_lock(bool v) { sim_put("set_lid_lock", (double)v); }
