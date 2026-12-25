// Two Dyno libraries in one program: the pump and a fan. Each has its own motor
// and wants its own calls. The first argument says what goes wrong. With
// `threads` as the second one the fan is called from a thread of its own.
#include "fan.h"
#include "pump.h"
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
static void wait_ms(int ms) { Sleep(ms); }
#else
#include <pthread.h>
#include <time.h>
static void wait_ms(int ms) {
    struct timespec t = {ms / 1000, (long)(ms % 1000) * 1000000};
    nanosleep(&t, NULL);
}
#endif

bool lid_closed(void) { return true; }
bool level(double *out) { *out = 0.10; return true; }
void set_pump(int64_t power) { printf("pump %d\n", (int)power); }
void set_light(bool on) { printf("light %d\n", (int)on); }
void set_fan(int64_t speed) { printf("fan %d\n", (int)speed); }

static const char *what = "";
static volatile sig_atomic_t heard, fan_runs, done;
static void on_int(int s) { (void)s; heard = 1; }

#ifndef _WIN32
static void *fan_thread(void *a) {
    printf("fan: %d\n", (int)fan_spin(5));
    fan_runs = 1;
    while (!done) {
        wait_ms(10);
        if (strcmp(what, "fan-stuck")) fan_dyno_look();
    }
    printf("fan at the end: %d\n", (int)fan_spin(3));
    fan_dyno_stop();
    return a;
}
#endif

int main(int argc, char **argv) {
    bool threads = argc > 2 && !strcmp(argv[2], "threads");
    if (argc > 1) what = argv[1];
    setvbuf(stdout, NULL, _IONBF, 0);
    // before the first call into a library, so that the libraries know of it
    if (!strcmp(what, "ctrlc")) signal(SIGINT, on_int);
    printf("pump: %d\n", (int)pump_run(50));
#ifndef _WIN32
    pthread_t t;
    if (threads) {
        pthread_create(&t, NULL, fan_thread, NULL);
        while (!fan_runs) wait_ms(1);
    }
#endif
    if (!threads) printf("fan: %d\n", (int)fan_spin(5));
    if (!strcmp(what, "exit")) exit(3);
    if (!strcmp(what, "crash")) abort();
    if (!strcmp(what, "ctrlc")) {
        raise(SIGINT);
        for (int i = 0; i < 200 && !heard; i++) wait_ms(10);
        printf("heard %d, pump: %d\n", (int)heard, (int)pump_run(50));
    }
    // three seconds for the stuck ones, a tenth of one otherwise
    for (int i = 0; i < 300; i++) {
        wait_ms(10);
        if (strcmp(what, "pump-stuck")) pump_dyno_look();
        if (!threads && strcmp(what, "fan-stuck")) fan_dyno_look();
        if (i == 10 && !strstr(what, "stuck")) break;
    }
    pump_dyno_stop();
    done = 1;
#ifndef _WIN32
    if (threads) pthread_join(t, NULL);
#endif
    if (!threads) {
        printf("fan at the end: %d\n", (int)fan_spin(3));
        fan_dyno_stop();
    }
    return 0;
}
