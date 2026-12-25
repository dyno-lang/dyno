#include <unistd.h>

void wait_forever(void) {
    for (;;) pause();
}

void fall_over(void) {
    volatile int *nowhere = 0;
    *nowhere = 1;
}
