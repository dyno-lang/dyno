// A C program around the arm as a library. It gives the settings before
// anything else.
#include <stdio.h>
#include "arm.h"

static void say(const char *what, const char *no) {
    printf("%s: %s\n", what, no ? no : "taken");
}

int main(void) {
    say("speed 0.5", arm_dyno_set_speed(0.5));
    say("speed nan", arm_dyno_set_speed(0.0 / 0.0));
    say("speed -0.1", arm_dyno_set_speed(-0.1));
    say("rounds 9", arm_dyno_set_rounds(9));
    say("name", arm_dyno_set_name("left"));
    printf("step: %d\n", arm_step());
    printf("rounds: %lld\n", (long long)arm_rounds_left());
    arm_dyno_stop();
    return 0;
}
