#include "hw27.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
bool up_pressed() { double v = 0; sim_get("up_pressed", &v); return static_cast<bool>(v); }
bool down_pressed() { double v = 0; sim_get("down_pressed", &v); return static_cast<bool>(v); }
bool something_under_bed() { double v = 0; sim_get("something_under_bed", &v); return static_cast<bool>(v); }
double bed_height() { double v = 0; sim_get("bed_height", &v); return static_cast<double>(v); }
double back_angle() { double v = 0; sim_get("back_angle", &v); return static_cast<double>(v); }
double target_back_angle() { double v = 0; sim_get("target_back_angle", &v); return static_cast<double>(v); }
void set_bed_height_speed(double v) { sim_put("set_bed_height_speed", v); }
void set_back_speed(double v) { sim_put("set_back_speed", v); }
