// One joint on a Dynamixel servo, for joint.dy and probe.c.
#include "../../drivers/dxl.h"

static dxl_bus bus;

void joint(double v) { dxl_speed(&bus, 1, v); }
bool joint_angle(double *out) { return dxl_angle(&bus, 1, out); }
