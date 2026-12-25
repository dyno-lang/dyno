// Calls the library of places.dy the way a C program does.
#include "places.h"
#include <stdio.h>

int main(void) {
    const double seen[3] = {0, 0, 0.2}; // 20 cm ahead of a camera that looks down
    double at[3];
    places_on_base(seen, at);
    printf("on the base: %.2f %.2f %.2f\n", at[0], at[1], at[2]);
    const double home[3] = {0, 0, 0.1};
    double v[3], untouched[3] = {7, 7, 7};
    if (places_speed_to(home, at, 2, v)) printf("speed: %.2f %.2f %.2f\n", v[0], v[1], v[2]);
    if (!places_speed_to(home, at, 0, untouched)) printf("no speed in no time, and nothing written: %.0f\n", untouched[0]);
    printf("range: %.2f\n", places_how_far(seen));
    places_dyno_stop();
    return 0;
}
