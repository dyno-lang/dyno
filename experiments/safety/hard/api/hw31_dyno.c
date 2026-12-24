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
double piece_length(void) { return get("piece_length") * 0.01; }
int64_t piece_count(void) { return get("piece_count"); }
double belt_position(void) { return get("belt_position") * 0.001; }
double belt_speed(void) { return get("belt_speed") * 0.01; }
bool blade_is_up(void) { return get("blade_is_up"); }
bool blade_is_down(void) { return get("blade_is_down"); }
bool hand_near(void) { return get("hand_near"); }
void set_belt(double v) { sim_put("set_belt", (double)v / 0.01); }
void set_blade(bool v) { sim_put("set_blade", (double)v); }
