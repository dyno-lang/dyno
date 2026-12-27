#include <signal.h>
#include <unistd.h>

#include "c/nowhere.h"

void wait_forever(void) {
    for (;;) pause();
}

void fall_over(void) {
    *NOWHERE = 1;
}

void hit_trap(void) {
    raise(SIGTRAP);
}
