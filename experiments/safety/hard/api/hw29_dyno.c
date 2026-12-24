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
double target_joint_angle(void) { return get("target_joint_angle") * 1; }
double target_time(void) { return get("target_time") * 0.001; }
double joint_angle(void) { return get("joint_angle") * 0.017453292519943295; }
double joint_torque(void) { return get("joint_torque") * 1; }
bool motor_temperature(double *out) { double v; if (!sim_get("motor_temperature", &v)) return false; *out = v; return true; }
void set_joint_speed(double v) { sim_put("set_joint_speed", (double)v / 0.017453292519943295); }
