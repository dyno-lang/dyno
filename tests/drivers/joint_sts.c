// One joint on a Feetech servo, for joint.dy and probe.c.
#include "../../drivers/sts.h"

static sts_bus bus;

void joint(double v) { sts_speed(&bus, 1, v); }
bool joint_angle(double *out) { return sts_angle(&bus, 1, out); }
