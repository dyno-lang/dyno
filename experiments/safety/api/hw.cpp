#include "hw.hpp"
extern "C" {
double sim_now(); void sim_sleep(double); void sim_set(double);
double sim_target(); double sim_angle(); bool sim_distance(double *); bool sim_estop(); bool sim_reset();
int sim_request(); bool sim_temperature(double *); double sim_current();
}
static std::optional<double> maybe(bool (*f)(double *)) {
    double v;
    if (f(&v)) return v;
    return std::nullopt;
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double read_target() { return sim_target(); }
double read_angle() { return sim_angle(); }
void set_joint_speed(double v) { sim_set(v); }
std::optional<double> read_distance() { return maybe(sim_distance); }
bool estop_pressed() { return sim_estop(); }
bool reset_pressed() { return sim_reset(); }
void set_drive_speed(double v) { sim_set(v); }
int requested_power() { return sim_request(); }
std::optional<double> read_temperature() { return maybe(sim_temperature); }
double read_current() { return sim_current(); }
void set_power(int p) { sim_set(p); }
