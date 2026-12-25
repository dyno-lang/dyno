// A hand and a camera made of numbers, so that reach.dy runs without a robot.
// A point comes and goes as three numbers, x, y and z in metres.
#include <stdbool.h>

static double height = 0.40;

// The speed comes every 20 ms here. On a robot, go by the clock.
void lift(double speed) {
    height += speed * 0.02;
}

bool hand_height(double *out) {
    *out = height;
    return true;
}

// The top of a box 5 cm high, 40 cm in front of the base: 60 cm along the line
// of sight of the camera, and 3.5 cm below it.
bool seen(double out[3]) {
    out[0] = 0.60104;
    out[1] = 0;
    out[2] = -0.03536;
    return true;
}
