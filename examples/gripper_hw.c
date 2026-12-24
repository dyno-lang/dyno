// Made-up hardware for gripper.dy, so that it runs on a desk.
#include <stdbool.h>
#include <stdio.h>

static bool guard = true;
static double fingers = 0;

bool guard_closed(void) { return guard; }
bool finger_force(double *out) {
    *out = fingers * 0.1;
    return true;
}
void squeeze(double force) {
    if (force != fingers) {
        printf("fingers: %.1f N\n", force);
        fflush(stdout);
    }
    fingers = force;
}

// for the desk only: somebody opens the guard
void open_guard(void) { guard = false; }
