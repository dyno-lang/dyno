// Feetech STS and SMS bus servos, such as the STS3215 of the SO-100 and SO-101
// arms, for the C side of a Dyno program.
//
// Written from Feetech's documents and tried against a stand-in that speaks
// the protocol (standin.py). Never run on a real servo. README.md has what to
// check on a real one first.
//
//   static sts_bus bus;
//   void shoulder(double v) { sts_speed(&bus, 1, v); }                    // motor fn shoulder(v: Speed)
//   bool shoulder_angle(double *out) { return sts_angle(&bus, 1, out); }  // sensor fn shoulder_angle() -> rad? fresh 100ms
#ifndef DYNO_STS_H
#define DYNO_STS_H
#include <stdbool.h>
#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    const char *port; // such as "/dev/ttyUSB0". Left out, it is what STS_PORT says
    int baud;         // left out, it is what STS_BAUD says, or 1000000
    struct bus *bus;  // the driver's own
} sts_bus;

// The angle of servo `id` in radians, 0 in the middle of its turn. True for a
// reading that is new since the last call.
bool sts_angle(sts_bus *bus, int id, double *out);

// How fast servo `id` is to turn, in radians a second. 0 means: stay where you are.
void sts_speed(sts_bus *bus, int id, double v);

#ifdef __cplusplus
}
#endif
#endif
