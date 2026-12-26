// The joint: it is a quarter of a radian round, and says what it gets.
#include <stdbool.h>
#include <stdio.h>

bool angle(double *out) {
    *out = 0.25;
    return true;
}

void turn(double v) {
    printf("turn %.2f\n", v);
    fflush(stdout);
}
