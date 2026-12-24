#include "hw32.hpp"
extern "C" {
double sim_now();
void sim_sleep(double);
bool sim_get(const char *, double *);
void sim_put(const char *, double);
}
double now() { return sim_now(); }
void sleep_for(double s) { sim_sleep(s); }
double seam_length() { double v = 0; sim_get("seam_length", &v); return static_cast<double>(v); }
double torch_position() { double v = 0; sim_get("torch_position", &v); return static_cast<double>(v); }
double gas_flow() { double v = 0; sim_get("gas_flow", &v); return static_cast<double>(v); }
bool arc_burning() { double v = 0; sim_get("arc_burning", &v); return static_cast<bool>(v); }
bool curtain_closed() { double v = 0; sim_get("curtain_closed", &v); return static_cast<bool>(v); }
void set_torch(bool v) { sim_put("set_torch", v); }
void set_gas_valve(bool v) { sim_put("set_gas_valve", v); }
void set_torch_speed(double v) { sim_put("set_torch_speed", v); }
