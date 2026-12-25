// The pump and the fan of tests/lib, two Dyno libraries in one program, called
// from a thread that keeps signals away. The first argument says what happens:
//   pump-stuck, fan-stuck   that library gets no more calls
//   own                     the program has its own handler for Ctrl+C
// With a second argument the fan is the first library that is called.
#include "fan.h"
#include "pump.h"
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

static const char *what = "";
static bool fan_first;
static volatile sig_atomic_t heard, called, ready;

static void on_int(int s) {
    (void)s;
    heard = 1;
}

static void wait_ms(int ms) {
    struct timespec t = {ms / 1000, (long)(ms % 1000) * 1000000};
    nanosleep(&t, NULL);
}

static void say(const char *name, int v) {
    char text[40];
    snprintf(text, sizeof text, "%s %d\n", name, v);
    if (write(1, text, strlen(text)) < 0) {}
}

bool lid_closed(void) { return true; }
bool level(double *out) {
    *out = 0.10;
    return true;
}
void set_pump(int64_t power) { say("pump", (int)power); }
void set_light(bool on) { (void)on; }
void set_fan(int64_t speed) { say("fan", (int)speed); }

static void *work(void *arg) {
    sigset_t all;
    sigfillset(&all);
    pthread_sigmask(SIG_BLOCK, &all, NULL);
    if (fan_first) fan_spin(5);
    pump_run(50);
    if (!fan_first) fan_spin(5);
    called = 1;
    for (int i = 0;; i += ready) {
        wait_ms(10);
        if (strcmp(what, "pump-stuck") || i < 10) pump_dyno_look();
        if (strcmp(what, "fan-stuck") || i < 10) fan_dyno_look();
    }
    return arg;
}

int main(int argc, char **argv) {
    pthread_t t;
    if (argc > 1) what = argv[1];
    fan_first = argc > 2;
    setvbuf(stdout, NULL, _IONBF, 0);
    if (!strcmp(what, "own")) signal(SIGINT, on_int);
    pthread_create(&t, NULL, work, NULL);
    while (!called) wait_ms(1);
    printf("ready\n");
    ready = 1;
    for (int i = 0; i < 1000 && !heard; i++) wait_ms(10);
    wait_ms(100);
    printf("heard %d\n", (int)heard);
    return 0;
}
