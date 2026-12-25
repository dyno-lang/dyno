// Firmware for the tests that runs on this computer. A timer signal is the
// interrupt, and the serial port is the terminal.
#ifdef __linux__
#define _GNU_SOURCE
#endif
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

double dyno_now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
}

void dyno_sleep(double seconds) {
    struct timespec t = {(time_t)seconds, (long)((seconds - (double)(time_t)seconds) * 1e9)};
    while (nanosleep(&t, &t) != 0) {}
}

void dyno_write(const char *text, int n) { fwrite(text, 1, (size_t)n, stdout); }

void dyno_halt(void) {
    fflush(stdout);
    _exit(101);
}

static void (*tick)(void);

static void interrupt(int s) {
    (void)s;
    tick();
}

// Calls `dyno_tick` of the program every millisecond. A firmware may leave that
// out, and so can a test.
void desk_start(void (*dyno_tick)(void)) {
    tick = dyno_tick;
    if (!tick) return;
    signal(SIGALRM, interrupt);
    struct itimerval every = {{0, 1000}, {0, 1000}};
    setitimer(ITIMER_REAL, &every, NULL);
}

// What a firmware reads from its linker script.
void *desk_stack(void) {
    pthread_t t = pthread_self();
#ifdef __APPLE__
    return (char *)pthread_get_stackaddr_np(t) - pthread_get_stacksize_np(t);
#else
    pthread_attr_t a;
    void *low = NULL;
    size_t size;
    if (pthread_getattr_np(t, &a)) return NULL;
    if (pthread_attr_getstack(&a, &low, &size)) low = NULL;
    pthread_attr_destroy(&a);
    return low;
#endif
}
