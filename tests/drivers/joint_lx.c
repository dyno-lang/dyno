// One joint on a Hiwonder servo, for joint.dy and probe.c.
#include "../../drivers/lx.h"

static lx_bus bus;

void joint(double v) { lx_speed(&bus, 1, v); }
bool joint_angle(double *out) { return lx_angle(&bus, 1, out); }
