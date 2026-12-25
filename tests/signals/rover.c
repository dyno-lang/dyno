// The C side of tests/signals/rover.dy. HOW says what it does to signals:
//   hang    the bus keeps every signal away and never comes back
//   shut    the bus keeps every signal away, and comes back without letting them
//           in. A kill for the program has arrived by then.
//   own     the SDK puts its own handlers on Ctrl+C and kill, after the program started
//   early   the SDK had a handler on SIGUSR1 before the program started
//   inside  the driver is paused in the middle of its first command
#include <pthread.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static bool how(const char *what) {
    const char *h = getenv("HOW");
    return h && strcmp(h, what) == 0;
}

// these run inside signal handlers too
static void say(const char *text) {
    if (write(1, text, strlen(text)) < 0) {}
}

static volatile sig_atomic_t got_off, calls;

static void on_ask(int s) {
    (void)s;
    say("sdk: asked to end\n");
}
static void on_usr1(int s) {
    (void)s;
    say("sdk: usr1\n");
}

__attribute__((constructor)) static void early(void) {
    if (how("early")) signal(SIGUSR1, on_usr1);
}

void setup(void) {
    setvbuf(stdout, NULL, _IONBF, 0);
    if (how("own")) {
        signal(SIGINT, on_ask);
        signal(SIGTERM, on_ask);
    }
}

void bus(void) {
    sigset_t all;
    if (!how("hang") && !how("shut")) return;
    sigfillset(&all);
    pthread_sigmask(SIG_BLOCK, &all, NULL);
    if (how("hang")) for (;;) sleep(1);
    kill(getpid(), SIGTERM);
}

// the program asks this in every round
bool paused(void) {
    static bool told;
    struct sigaction now;
    if (how("own") && !told && sigaction(SIGINT, NULL, &now) == 0 && now.sa_handler != on_ask) {
        told = true;
        say("sdk: its handler is not the first any more\n");
    }
    return got_off;
}

bool wall(double *out) {
    *out = 2.0;
    return true;
}

void drive(double v) {
    char text[40];
    if (calls++ == 0 && how("inside")) raise(SIGTSTP); // nothing was done with the value yet
    snprintf(text, sizeof text, "drive %g\n", v);
    say(text);
    if (v == 0) got_off = 1;
}
