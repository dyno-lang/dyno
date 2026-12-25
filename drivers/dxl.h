// Dynamixel servos that speak Protocol 2.0, the X series: XL330, XL430, XC430,
// XM430, XH430 and their kind. For the C side of a Dyno program.
//
// Written from the ROBOTIS e-Manual and tried against a stand-in that speaks
// the protocol (standin.py). Never run on a real servo. README.md has what to
// check on a real one first.
//
//   static dxl_bus bus;
//   void shoulder(double v) { dxl_speed(&bus, 1, v); }                    // motor fn shoulder(v: Speed)
//   bool shoulder_angle(double *out) { return dxl_angle(&bus, 1, out); }  // sensor fn shoulder_angle() -> rad? fresh 100ms
#ifndef DYNO_DXL_H
#define DYNO_DXL_H
#include <stdbool.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    const char *port; // such as "/dev/ttyUSB0". Left out, it is what DXL_PORT says
    int baud;         // left out, it is what DXL_BAUD says, or 57600
    struct bus *bus;  // the driver's own
} dxl_bus;

// The angle of servo `id` in radians, 0 in the middle of its turn. True for a
// reading that is new since the last call.
bool dxl_angle(dxl_bus *bus, int id, double *out);

// How fast servo `id` is to turn, in radians a second. 0 means: stay where you are.
void dxl_speed(dxl_bus *bus, int id, double v);

#ifdef __cplusplus
}
#endif
#endif
