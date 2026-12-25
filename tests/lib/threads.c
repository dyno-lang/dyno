// The library is called from a thread that is not the first one, as in a
// program that keeps its first thread for something else. Ctrl+C comes to the
// first thread, and the program has its own way to end. With `after` as the
// argument it comes when the thread of the library is gone already, and with
// `inside` in the middle of a call to the motor.
#include "pump.h"
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <time.h>

static volatile sig_atomic_t asked, called;
static bool after, inside;
static void on_int(int s) { (void)s; asked = 1; }

bool lid_closed(void) { return true; }
bool level(double *out) { *out = 0.10; return true; }
void set_pump(int64_t power) {
    if (inside && power == 77) raise(SIGINT); // the driver has not done anything with the 77 yet
    printf("pump %d\n", (int)power);
}
void set_light(bool on) { printf("light %d\n", (int)on); }

static void wait_ms(int ms) {
    struct timespec t = {ms / 1000, (long)(ms % 1000) * 1000000};
    nanosleep(&t, NULL);
}

static void *calls(void *a) {
    if (inside) {
        printf("asked for 77: %d\n", (int)pump_run(77));
        dyno_stop();
        return a;
    }
    printf("asked for 250: %d\n", (int)pump_run(250));
    called = 1;
    while (!asked && !after) {
        wait_ms(10);
        dyno_look();
    }
    printf("asked at the end: %d\n", (int)pump_run(40));
    dyno_stop();
    return a;
}

int main(int argc, char **argv) {
    pthread_t t;
    setvbuf(stdout, NULL, _IONBF, 0);
    after = argc > 1 && !strcmp(argv[1], "after");
    inside = argc > 1 && !strcmp(argv[1], "inside");
    signal(SIGINT, on_int);
    pthread_create(&t, NULL, calls, NULL);
    if (after || inside) pthread_join(t, NULL);
    if (!inside) {
        while (!called) wait_ms(1);
        raise(SIGINT); // to this thread, not to the one that calls the library
    }
    if (!after && !inside) pthread_join(t, NULL);
    printf("the program heard it: %d, and ends in its own way\n", (int)asked);
    return 0;
}
