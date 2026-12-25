// Hiwonder and LewanSoul bus servos, such as the LX-16A, the LX-224 and the
// HTD-45H. For the C side of a Dyno program.
//
// Written from the maker's protocol document and tried against a stand-in
// that speaks the protocol (standin.py). Never run on a real servo. README.md
// has what to check on a real one first.
//
//   static lx_bus bus;
//   void shoulder(double v) { lx_speed(&bus, 1, v); }                    // motor fn shoulder(v: Speed)
//   bool shoulder_angle(double *out) { return lx_angle(&bus, 1, out); }  // sensor fn shoulder_angle() -> rad? fresh 100ms
#ifndef DYNO_LX_H
#define DYNO_LX_H
#include <stdbool.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    const char *port; // such as "/dev/ttyUSB0". Left out, it is what LX_PORT says
    int baud;         // left out, it is what LX_BAUD says, or 115200
    struct bus *bus;  // the driver's own
} lx_bus;

// The angle of servo `id` in radians, 0 in the middle of its turn. True for a
// reading that is new since the last call.
bool lx_angle(lx_bus *bus, int id, double *out);

// How fast servo `id` is to turn, in radians a second. 0 means: stay where you are.
void lx_speed(lx_bus *bus, int id, double v);

#ifdef __cplusplus
}
#endif
#endif
