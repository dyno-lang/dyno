// Dyno passes measurements in SI units.
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
double sim_now(void); void sim_sleep(double); void sim_set(double);
double sim_target(void); double sim_angle(void); bool sim_distance(double *); bool sim_estop(void); bool sim_reset(void);
int sim_request(void); bool sim_temperature(double *); double sim_current(void);

double dyno_now(void) { return sim_now(); }
void dyno_sleep(double s) { sim_sleep(s); }
double read_target(void) { return sim_target(); }
double read_angle(void) { return sim_angle() * M_PI / 180; }
void set_joint_speed(double v) { sim_set(v * 180 / M_PI); }
bool read_distance(double *m) {
    if (!sim_distance(m)) return false;
    *m /= 1000;
    return true;
}
bool estop_pressed(void) { return sim_estop(); }
bool reset_pressed(void) { return sim_reset(); }
void set_drive_speed(double v) { sim_set(v); }
int64_t requested_power(void) { return sim_request(); }
bool read_temperature(double *c) { return sim_temperature(c); }
double read_current(void) { return sim_current() / 1000; }
void set_power(int64_t p) { sim_set((double)p); }
