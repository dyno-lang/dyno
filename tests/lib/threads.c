// The library is called from a thread that is not the first one, as in a
// program that keeps its first thread for something else. Ctrl+C comes to the
// first thread, and the program has its own way to end.
#include "pump.h"
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <time.h>

static volatile sig_atomic_t asked, called;
static void on_int(int s) { (void)s; asked = 1; }

bool lid_closed(void) { return true; }
bool level(double *out) { *out = 0.10; return true; }
void set_pump(int64_t power) { printf("pump %d\n", (int)power); }
void set_light(bool on) { printf("light %d\n", (int)on); }

static void wait_ms(int ms) {
    struct timespec t = {ms / 1000, (long)(ms % 1000) * 1000000};
    nanosleep(&t, NULL);
}

static void *calls(void *a) {
    printf("asked for 250: %d\n", (int)pump_run(250));
    called = 1;
    while (!asked) {
        wait_ms(10);
        dyno_look();
    }
    printf("asked after Ctrl+C: %d\n", (int)pump_run(40));
    dyno_stop();
    return a;
}

int main(void) {
    pthread_t t;
    setvbuf(stdout, NULL, _IONBF, 0);
    signal(SIGINT, on_int);
    pthread_create(&t, NULL, calls, NULL);
    while (!called) wait_ms(1);
    raise(SIGINT); // to this thread, not to the one that calls the library
    pthread_join(t, NULL);
    printf("the program ends in its own way\n");
    // and a second one, now that the thread of the library is gone
    asked = 0;
    raise(SIGINT);
    printf("asked again: %d\n", (int)asked);
    return 0;
}
