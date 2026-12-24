#include "hw31.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double piece_length() { double v = 0; sim_get("piece_length", &v); return static_cast<double>(v); }
int piece_count() { double v = 0; sim_get("piece_count", &v); return static_cast<int>(v); }
double belt_position() { double v = 0; sim_get("belt_position", &v); return static_cast<double>(v); }
double belt_speed() { double v = 0; sim_get("belt_speed", &v); return static_cast<double>(v); }
bool blade_is_up() { double v = 0; sim_get("blade_is_up", &v); return static_cast<bool>(v); }
bool blade_is_down() { double v = 0; sim_get("blade_is_down", &v); return static_cast<bool>(v); }
bool hand_near() { double v = 0; sim_get("hand_near", &v); return static_cast<bool>(v); }
void set_belt(double v) { sim_put("set_belt", v); }
void set_blade(bool v) { sim_put("set_blade", v); }
