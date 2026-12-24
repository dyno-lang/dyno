#include "hw22.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double wanted_rotor_speed() { double v = 0; sim_get("wanted_rotor_speed", &v); return static_cast<double>(v); }
double rotor_speed() { double v = 0; sim_get("rotor_speed", &v); return static_cast<double>(v); }
double vibration() { double v = 0; sim_get("vibration", &v); return static_cast<double>(v); }
bool lid_closed() { double v = 0; sim_get("lid_closed", &v); return static_cast<bool>(v); }
bool lid_locked() { double v = 0; sim_get("lid_locked", &v); return static_cast<bool>(v); }
void set_rotor(double v) { sim_put("set_rotor", v); }
void set_lid_lock(bool v) { sim_put("set_lid_lock", v); }
