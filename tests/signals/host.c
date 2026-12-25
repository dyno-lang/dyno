// A program around the library of tests/signals/elbow.dy. As many servers and
// robot frameworks do, it keeps signals away from the thread that does the work
// and leaves them to its first thread. The argument says what happens:
//   stuck   the thread that calls the library hangs
//   own     the program has its own handler for Ctrl+C, set before the first call
//   late    the same, set after the first call
#include "elbow.h"
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static const char *what = "";
static volatile sig_atomic_t heard, called, ready;

static void on_int(int s) {
    (void)s;
    heard = 1;
}

static void wait_ms(int ms) {
    struct timespec t = {ms / 1000, (long)(ms % 1000) * 1000000};
    nanosleep(&t, NULL);
}

bool angle(double *out) {
    *out = 0.5;
    return true;
}

void turn(double v) {
    char text[40];
    snprintf(text, sizeof text, "turn %g\n", v);
    if (write(1, text, strlen(text)) < 0) {}
}

static void *work(void *arg) {
    sigset_t all;
    sigfillset(&all);
    pthread_sigmask(SIG_BLOCK, &all, NULL);
    elbow_go(0.5);
    called = 1;
    for (int i = 0;; i += ready) {
        if (!strcmp(what, "stuck") && i == 10) for (;;) sleep(1);
        wait_ms(10);
        dyno_look();
    }
    return arg;
}

int main(int argc, char **argv) {
    pthread_t t;
    if (argc > 1) what = argv[1];
    setvbuf(stdout, NULL, _IONBF, 0);
    if (!strcmp(what, "own")) signal(SIGINT, on_int);
    pthread_create(&t, NULL, work, NULL);
    while (!called) wait_ms(1);
    if (!strcmp(what, "late")) {
        // the library puts its own handler back at its next look at the rules
        struct sigaction now;
        signal(SIGINT, on_int);
        for (int i = 0; i < 2000; i++) {
            sigaction(SIGINT, NULL, &now);
            if (now.sa_handler != on_int) break;
            wait_ms(1);
        }
    }
    printf("ready\n");
    ready = 1;
    for (int i = 0; i < 1000 && !heard; i++) wait_ms(10);
    wait_ms(100);
    printf("the program heard it: %d, and ends in its own way\n", (int)heard);
    return 0;
}
