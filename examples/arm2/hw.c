// The C side of arm2.dy: a line for each motor and each sensor. The shoulder
// is the servo with id 1 and the elbow has id 2. The port is what STS_PORT says.
#include "../../drivers/sts.h"

static sts_bus bus;

void shoulder(double v) { sts_speed(&bus, 1, v); }
void elbow(double v) { sts_speed(&bus, 2, v); }
bool shoulder_angle(double *out) { return sts_angle(&bus, 1, out); }
bool elbow_angle(double *out) { return sts_angle(&bus, 2, out); }
