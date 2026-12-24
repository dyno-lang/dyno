// Calls the library made from pump.dy. The first argument says what goes wrong.
// It is written so that a C++ compiler takes it too.
#include "pump.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
static void wait_ms(int ms) { Sleep(ms); }
static DWORD WINAPI other(LPVOID a) { pump_run(10); return a != NULL; }
static void from_another_thread(void) { WaitForSingleObject(CreateThread(NULL, 0, other, NULL, 0, NULL), INFINITE); }
#else
#include <pthread.h>
#include <time.h>
static void wait_ms(int ms) {
    struct timespec t;
    t.tv_sec = ms / 1000;
    t.tv_nsec = (long)(ms % 1000) * 1000000;
    nanosleep(&t, NULL);
}
static void *other(void *a) { pump_run(10); return a; }
static void from_another_thread(void) {
    pthread_t t;
    pthread_create(&t, NULL, other, NULL);
    pthread_join(t, NULL);
}
#endif

static bool lid = true, blind = false;

bool lid_closed(void) { return lid; }
bool level(double *out) { *out = 0.10; return !blind; }
void set_pump(int64_t power) { printf("pump %d\n", (int)power); }
void set_light(bool on) { printf("light %d\n", (int)on); }

int main(int argc, char **argv) {
    const char *what = argc > 1 ? argv[1] : "";
    double m = 0;
    setvbuf(stdout, NULL, _IONBF, 0);
    if (!strcmp(what, "early")) dyno_stop();
    if (!strcmp(what, "blind")) blind = true;
    printf("asked for 250: %d\n", (int)pump_run(250));
    printf("power now %d\n", (int)pump_power_now());
    if (pump_missing(0.40, &m)) printf("missing %.2f m\n", m);
    else printf("no level\n");
    pump_light(false);
    if (!strcmp(what, "stuck")) wait_ms(3000);
    if (!strcmp(what, "rest")) {
        // every motor has its `off` value, so nobody has to call
        pump_run(0);
        pump_light(true);
        wait_ms(400);
        printf("asked after a rest: %d\n", (int)pump_run(30));
    }
    if (!strcmp(what, "exit")) exit(3);
    if (!strcmp(what, "crash")) abort();
    if (!strcmp(what, "failed")) {
        // the program above failed, and takes its time to leave
        dyno_failed();
        wait_ms(300);
        printf("asked after it failed: %d\n", (int)pump_run(40));
        return 4;
    }
    if (!strcmp(what, "panic")) pump_third(7);
    if (!strcmp(what, "thread")) from_another_thread();
    if (!strcmp(what, "after")) {
        dyno_stop();
        printf("asked after the end: %d\n", (int)pump_run(40));
        return 0;
    }
    lid = false;
    for (int i = 0; i < 4; i++) {
        wait_ms(10);
        dyno_look();
    }
    printf("asked with the lid open: %d\n", (int)pump_run(40));
    printf("third is %d\n", (int)pump_third(2));
    dyno_stop();
    return 0;
}
