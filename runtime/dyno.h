// Runtime for programs written in Dyno. It is included in every program.
#ifdef DY_BARE
// A microcontroller. There is no operating system, so the firmware around the
// program has the clock and the serial port, and there is one thread.
#ifndef DY_HOST_CLOCK
#define DY_HOST_CLOCK
#endif
#ifdef DY_PARALLEL
#undef DY_PARALLEL
#define DY_IN_TURN
#endif
#endif
#ifdef __linux__
#define _GNU_SOURCE
#include <sched.h>
#endif
#ifdef _WIN32
#define __USE_MINGW_ANSI_STDIO 1
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <mmsystem.h>
#include <fcntl.h>
#include <io.h>
#define flockfile _lock_file
#define funlockfile _unlock_file
#endif
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#ifndef DY_BARE
#include <setjmp.h>
#include <signal.h>
#include <stdio.h>
#include <time.h>
#endif

// Programs with a parallel loop define DY_PARALLEL. Then every thread needs
// its own copy of the state below.
#ifdef DY_PARALLEL
#include <pthread.h>
#include <stdatomic.h>
#include <unistd.h>
#define DY_LOCAL static _Thread_local
#else
#define DY_LOCAL static
#endif

typedef char dy_unit;
typedef struct { char *p; int64_t len, cap; } dy_str; // cap 0: the text is part of the program

#define DY_LIT(s, n) ((dy_str){(char *)(s), (n), 0})
// The name a function from C has in the linker. A second name here keeps it from
// clashing with the headers above.
#define DY_TEXT_(x) #x
#define DY_TEXT(x) DY_TEXT_(x)
#define DY_SYMBOL(name) __asm__(DY_TEXT(__USER_LABEL_PREFIX__) #name)
#ifdef _WIN32
// Windows counts time in steps of 16 ms and turns `\n` into two characters,
// unless it is told not to.
__attribute__((constructor)) static void dy_setup(void) {
    timeBeginPeriod(1);
    SetConsoleOutputCP(CP_UTF8);
    _setmode(1, _O_BINARY);
    _setmode(2, _O_BINARY);
}
static double dy_clock(void) {
    LARGE_INTEGER n, per;
    QueryPerformanceCounter(&n);
    QueryPerformanceFrequency(&per);
    return (double)n.QuadPart / (double)per.QuadPart;
}
static void dy_nap(double d) {
    double end = dy_clock() + d, left;
    while ((left = end - dy_clock()) > 0) Sleep(left > 1e6 ? 1000000000 : (DWORD)(left * 1e3) + (left < 0.001));
}
#elif !defined(DY_BARE)
static double dy_clock(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
}
static void dy_nap(double d) {
    if (d > 1e9) d = 1e9;
    struct timespec t = {(time_t)d, (long)((d - (double)(time_t)d) * 1e9)};
    while (nanosleep(&t, &t) != 0) {}
}
#endif

#define DY_COLD __attribute__((noinline, cold, noreturn))
// For a function that can call itself: its last call is not made a jump, and
// it is not made a loop, so that the stack shows how deep it is.
#if defined(__clang__)
#define DY_CALLS_STAY __attribute__((disable_tail_calls))
#elif defined(DY_BARE)
#define DY_CALLS_STAY __attribute__((optimize("no-optimize-sibling-calls")))
#else
// GCC copies a small function that calls itself into itself a few levels deep.
// The look at the stack puts such a function over its limit for that, and
// `inline` raises the limit. Not on a chip, where the stack is small.
#define DY_CALLS_STAY __attribute__((optimize("no-optimize-sibling-calls"))) inline
#endif
#define DY_IF_NOT(c) if (__builtin_expect(!(c), 0))

static bool dy_testing, dy_virtual;
DY_LOCAL double dy_virtual_now;
static bool dy_world_busy; // the readings of a test are being moved on
#ifndef DY_BARE
static jmp_buf dy_test_exit;
DY_LOCAL jmp_buf *dy_catch; // set while this thread works on a parallel loop
#endif
DY_LOCAL int64_t dy_live;   // blocks that are allocated right now

#ifdef DY_BARE
extern void dyno_write(const char *text, int n);
extern void dyno_halt(void);
static void dy_put(const char *p, int64_t n) {
    for (; n > 0; p += 4096, n -= 4096) dyno_write(p, n > 4096 ? 4096 : (int)n);
}
static void dy_say(const char *s) { dy_put(s, (int64_t)strlen(s)); }
#endif

static int dy_int_text(char *t, uint64_t v, bool minus) {
    char b[24];
    int k = 0, n = 0;
    do b[k++] = (char)('0' + v % 10); while (v /= 10);
    if (minus) t[n++] = '-';
    while (k) t[n++] = b[--k];
    return n;
}

#ifdef DY_PARALLEL
static _Atomic bool dy_failed;
#define DY_FIRST() (!dy_catch || !atomic_exchange(&dy_failed, true))
#else
#define DY_FIRST() true
#endif

// ---- a recording of a run ----

// `--record` writes down everything that reaches the program from outside, in
// the order it came: every look at the clock, every reading, every answer of a C
// function, and when the rules of the motors were looked at. What the motors got
// is there too. `dyno replay` gives the program all of it again, without the
// robot, and the run is the same one.
// The C function of a sensor can say that its reading is older than the call
// that fetched it: `dyno_taken(0.2)` inside it is a reading from 200 ms ago.
// `fresh` counts from then. In a library the name has the library's in front.
static double dy_taken_ago;
#ifdef DY_TAKEN
#ifdef DY_API
void DY_API(taken)(double ago);
void DY_API(taken)(double ago) { dy_taken_ago = ago > 0 ? ago : 0; }
#else
void dyno_taken(double ago);
void dyno_taken(double ago) { dy_taken_ago = ago > 0 ? ago : 0; }
#endif
#endif

#if defined(DY_RECORD) || defined(DY_REPLAY)
DY_LOCAL bool dy_tape_mine; // only the thread that runs the program is on the recording
static int64_t dy_looks;    // how often the program has come round to its motors
static void dy_shut_down(bool crash);
#ifdef DY_MOTORS
static void dy_check(void);
static volatile bool dy_ended;
#endif
#endif

#ifdef DY_RECORD
#ifndef _WIN32
#include <fcntl.h>
#include <signal.h>
#include <unistd.h>
#endif
#ifndef O_BINARY
#define O_BINARY 0
#endif
static int dy_rec_fd = -1;
static char dy_rec_buf[1 << 16];
// A signal can come in the middle of a line. What it writes starts after the
// last whole one.
static volatile size_t dy_rec_whole, dy_rec_at;
static double dy_rec_start, dy_rec_saved;

static void dy_rec_save(void) {
#ifndef _WIN32
    // A signal comes when `write` is just done, and what it does writes too. It
    // has to wait until it is noted here what is in the file: a part would be
    // there twice, and a program that goes on after a pause would count wrong.
    // If the disk hangs, another thread turns the motors off all the same.
    sigset_t all, old;
    sigfillset(&all);
    pthread_sigmask(SIG_SETMASK, &all, &old);
#endif
    size_t done = 0, n = dy_rec_whole;
    while (done < n) {
        long k = (long)write(dy_rec_fd, dy_rec_buf + done, (unsigned)(n - done));
        if (k <= 0) break;
        done += (size_t)k;
    }
    memmove(dy_rec_buf, dy_rec_buf + n, dy_rec_at - n);
    dy_rec_at -= n;
    dy_rec_whole = 0;
#ifndef _WIN32
    pthread_sigmask(SIG_SETMASK, &old, NULL);
#endif
}
static void dy_rec_text(const char *s) {
    size_t n = strlen(s);
    if (dy_rec_at + n > sizeof dy_rec_buf) dy_rec_save();
    if (dy_rec_fd < 0 || dy_rec_at + n > sizeof dy_rec_buf) return;
    memcpy(dy_rec_buf + dy_rec_at, s, n);
    dy_rec_at += n;
}
static void dy_rec_int(long long v) {
    char b[32];
    snprintf(b, sizeof b, " %lld", v);
    dy_rec_text(b);
}
// as short as it can be and still the same number when it is read again
static void dy_rec_num(double v) {
    char b[40];
    snprintf(b, sizeof b, " %.15g", v);
    if (strtod(b, NULL) != v) snprintf(b, sizeof b, " %.17g", v);
    dy_rec_text(b);
}
static void dy_rec_end(void) {
    dy_rec_text("\n");
    dy_rec_whole = dy_rec_at;
}
// The clock of a recorded run counts whole nanoseconds from its start, so that
// the same times can be given again.
static double dy_rec_clock(void) {
    int64_t ns = (int64_t)((dy_clock() - dy_rec_start) * 1e9);
    double t = (double)ns * 1e-9;
    if (dy_tape_mine) {
        dy_rec_text("t");
        dy_rec_int(ns);
        dy_rec_end();
        // a program that is killed loses a twentieth of a second at most
        if (t - dy_rec_saved > 0.05) {
            dy_rec_saved = t;
            dy_rec_save();
        }
    }
    return t;
}
static void dy_rec_look(void) {
    dy_rec_text("c");
    dy_rec_int(dy_looks);
    dy_rec_end();
}
// The run is stopped from outside, or it crashed. What the motors get now comes
// after this line.
static void dy_rec_stop(const char *why) {
    if (!dy_tape_mine) return;
    dy_rec_at = dy_rec_whole;
    dy_rec_text("stop ");
    dy_rec_text(why);
    dy_rec_int(dy_looks);
    dy_rec_end();
}
static const char *dy_rec_how = "end";
static void dy_rec_exit(void) {
    static bool done;
    if (!dy_tape_mine || done) return;
    done = true;
    dy_rec_at = dy_rec_whole;
    dy_rec_text(dy_rec_how);
    dy_rec_end();
    dy_rec_save();
}
static void dy_tape_begin(void) {
    const char *to = getenv("DYNO_RECORD");
    char name[64];
    if (!to || !*to) {
        time_t now = time(NULL);
        strftime(name, sizeof name, "run-%Y%m%d-%H%M%S.rec", localtime(&now));
        to = name;
    }
    dy_rec_fd = open(to, O_WRONLY | O_CREAT | O_TRUNC | O_BINARY, 0644);
    if (dy_rec_fd < 0) {
        fprintf(stderr, "can't write the recording %s, so the program doesn't start\n", to);
        exit(1);
    }
    fprintf(stderr, "recording to %s\n", to);
    dy_tape_mine = true;
    dy_rec_text(DY_TAPE_HEAD);
    dy_rec_whole = dy_rec_at;
    dy_rec_save();
    dy_rec_start = dy_clock();
    atexit(dy_rec_exit);
}
#endif

#ifdef DY_SETTINGS
static void dy_settings_reset(void); // every setting as it is written in the program
#endif
#ifdef DY_SETTINGS_TEXT
// A setting comes to a program as `name=value` when it starts, and the value
// is written as the program would write it.
#include <ctype.h>
#include <errno.h>
typedef struct { const char *name; double k; signed char d[6]; } dy_unit_row;
static void dy_setting_replayed(const char *name, const char *value);

// `-12`, `0.5`, `3e-2`. Gives where the number ends, or NULL if there is none.
static const char *dy_arg_number(const char *s, double *out) {
    const char *p = s;
    if (*p == '-') p++;
    if (!isdigit((unsigned char)*p)) return NULL;
    while (isdigit((unsigned char)*p)) p++;
    if (*p == '.' && isdigit((unsigned char)p[1])) {
        p++;
        while (isdigit((unsigned char)*p)) p++;
    }
    if (*p == 'e') {
        const char *q = p + 1;
        if (*q == '+' || *q == '-') q++;
        if (isdigit((unsigned char)*q)) {
            while (isdigit((unsigned char)*q)) q++;
            p = q;
        }
    }
    char b[64];
    size_t n = (size_t)(p - s);
    if (n >= sizeof b) return NULL;
    memcpy(b, s, n);
    b[n] = 0;
    *out = strtod(b, NULL);
    return isfinite(*out) ? p : NULL;
}
// 0 for a whole number from `lo` to `hi`, 1 for no whole number, 2 for one outside.
static int dy_arg_int(const char *s, long long lo, long long hi, long long *out) {
    const char *p = s;
    if (*p == '-') p++;
    if (!isdigit((unsigned char)*p)) return 1;
    while (isdigit((unsigned char)*p)) p++;
    if (*p) return 1;
    errno = 0;
    *out = strtoll(s, NULL, 10);
    return errno || *out < lo || *out > hi ? 2 : 0;
}
// A number with its unit, as `0.2rad/s`. 0 when it is one and measures what
// `want` says. 1: no number. 2: a number alone. 3: a unit that there is none
// of, with its name in `word`. 4: it measures something else.
static int dy_arg_qty(const char *s, const dy_unit_row *units, int n, const signed char *want, double *out, char *word, size_t room) {
    double v;
    const char *p = dy_arg_number(s, &v);
    if (!p) return 1;
    if (!*p) return 2;
    int d[6] = {0};
    char op = '*';
    for (;;) {
        const char *w = p;
        while (isalpha((unsigned char)*p) || *p == '_' || (p > w && isdigit((unsigned char)*p))) p++;
        size_t len = (size_t)(p - w);
        const dy_unit_row *u = NULL;
        for (int i = 0; i < n; i++) {
            if (strlen(units[i].name) == len && memcmp(units[i].name, w, len) == 0) u = &units[i];
        }
        if (!u) {
            snprintf(word, room, "%.*s", (int)(len ? len : strlen(w)), w);
            return 3;
        }
        int times = 1;
        if (*p == '^' && isdigit((unsigned char)p[1])) {
            times = p[1] - '0';
            p += 2;
        }
        for (int t = 0; t < times; t++) {
            v = op == '*' ? v * u->k : v / u->k;
            for (int i = 0; i < 6; i++) d[i] += op == '*' ? u->d[i] : -u->d[i];
        }
        if (!*p) break;
        if (*p != '/' && *p != '*') {
            snprintf(word, room, "%s", p);
            return 3;
        }
        op = *p++;
    }
    // an angle along a length is the length of the arc
    if (d[0] != 0 && d[5] > 0) d[5] = 0;
    for (int i = 0; i < 6; i++) {
        if (d[i] != want[i]) return 4;
    }
    *out = v;
    return 0;
}
#endif

#ifdef DY_REPLAY
static FILE *dy_tape;
static char dy_tape_line[1024], *dy_tape_at;
static char dy_tape_kind; // of the next line: t s x m c, S for `stop`, E for `end`, 0 when there is none
static char dy_tape_name[128];
static int64_t dy_tape_n, dy_tape_steps;
static double dy_tape_time;
static const char *dy_tape_how = "It ended as it did then: the program came to its end";

static char *dy_tape_word(void) {
    char *p = dy_tape_at;
    while (*p == ' ') p++;
    if (!*p || *p == '\n' || *p == '\r') return NULL;
    char *w = p;
    while (*p && *p != ' ' && *p != '\n' && *p != '\r') p++;
    if (*p) *p++ = 0;
    dy_tape_at = p;
    return w;
}
static double dy_tape_ago; // how old the next reading was, when its driver said so
static void dy_tape_next(void) {
    dy_tape_kind = 0;
    while (fgets(dy_tape_line, sizeof dy_tape_line, dy_tape)) {
        dy_tape_at = dy_tape_line;
        char *w = dy_tape_word(), *v;
        if (!w) continue;
        if (strcmp(w, "end") == 0) {
            dy_tape_kind = 'E';
            if (dy_tape_word()) dy_tape_how = "It ended as it did then: with a panic";
            return;
        }
        bool stop = strcmp(w, "stop") == 0;
        if (strcmp(w, "age") == 0) {
            // the reading in the next line was that old when it came
            v = dy_tape_word();
            dy_tape_ago = v ? strtod(v, NULL) : 0;
            continue;
        }
#ifdef DY_SETTINGS_TEXT
        // the settings that the run was started with
        if (strcmp(w, "setting") == 0 && (v = dy_tape_word())) {
            char *value = dy_tape_at;
            value[strcspn(value, "\r\n")] = 0;
            dy_setting_replayed(v, value);
            continue;
        }
#endif
        if (w[1] && !stop) continue; // the lines at the top say what the program has
        dy_tape_kind = stop ? 'S' : w[0];
        v = dy_tape_word();
        if (stop || (w[0] != 't' && w[0] != 'c')) {
            snprintf(dy_tape_name, sizeof dy_tape_name, "%s", v ? v : "");
            if (!stop) return;
            v = dy_tape_word();
        }
        dy_tape_n = v ? strtoll(v, NULL, 10) : 0;
        return;
    }
}
static DY_COLD void dy_tape_report(bool same, const char *other) {
    fflush(stdout);
    if (same) fprintf(stderr, "the same run again: %lld steps of the recording, %.3f s. %s\n", (long long)dy_tape_steps, dy_tape_time, dy_tape_how);
    else fprintf(stderr, "not the same run: %.3f s in, %s\n", dy_tape_time, other);
    _Exit(same ? 0 : 1);
}
// What a line of the recording did, and what the program does now.
static void dy_tape_say(char *b, size_t n, char kind, const char *name, bool then) {
    switch (kind) {
    case 't': snprintf(b, n, then ? "looked at the clock" : "looks at the clock"); break;
    case 'c': snprintf(b, n, then ? "looked at the rules of its motors" : "looks at the rules of its motors"); break;
    case 's': snprintf(b, n, "%s `%s`", then ? "read" : "reads", name); break;
    case 'x':
    case 'f': snprintf(b, n, "%s `%s`", then ? "called" : "calls", name); break;
    case 'm': snprintf(b, n, "%s `%s` a value", then ? "gave" : "gives", name); break;
    case 'S': snprintf(b, n, "was stopped"); break;
    default: snprintf(b, n, then ? "came to its end" : "comes to its end");
    }
}
static DY_COLD void dy_tape_apart(char kind, const char *name) {
    char a[200], b[200], all[480];
    dy_tape_say(a, sizeof a, dy_tape_kind, dy_tape_name, true);
#ifdef DY_MOTORS
    if (dy_ended) kind = 'E'; // the value is the motor's `off`
#endif
    dy_tape_say(b, sizeof b, kind, name, false);
    snprintf(all, sizeof all, "the recorded run %s, and this program %s", a, b);
    dy_tape_report(false, all);
}
// The recorded run was stopped here. The motors got their `off` values then, and
// get them now.
static DY_COLD void dy_tape_over(char kind, const char *name) {
    static bool again;
    static char how[300];
    if (dy_tape_kind == 0) {
        dy_tape_how = "The recording was cut off there";
        dy_tape_report(true, "");
    }
    if (again) dy_tape_apart(kind, name);
    again = true;
    bool stuck = strcmp(dy_tape_name, "stuck") == 0, crash = strcmp(dy_tape_name, "crash") == 0;
    const char *why = stuck ? "it was stuck for a tenth of a second with a motor on" : crash ? "it crashed" : "it was stopped from outside";
    // an answer from C is written down when it has come
    if ((kind == 's' || kind == 'x') && (stuck || crash)) snprintf(how, sizeof how, "It ended as it did then: %s, and `%s` had not come back", why, name);
    else snprintf(how, sizeof how, "It ended as it did then: %s", why);
    dy_tape_how = how;
    dy_tape_next();
    dy_shut_down(true);
    if (dy_tape_kind != 'E' && dy_tape_kind != 0) dy_tape_apart('E', "");
    dy_tape_report(true, "");
}
// The program is at something that the recording has an answer for.
static void dy_tape_want(char kind, const char *name) {
    if (dy_tape_kind == kind && (kind == 't' || strcmp(name, dy_tape_name) == 0)) return;
    if (dy_tape_kind == 'S' || dy_tape_kind == 0) dy_tape_over(kind, name);
    dy_tape_apart(kind, name);
}
static DY_COLD void dy_tape_damaged(void) {
    fflush(stdout);
    fprintf(stderr, "the recording is damaged after %lld steps\n", (long long)dy_tape_steps);
    _Exit(2);
}
static long long dy_tape_int(void) {
    char *w = dy_tape_word();
    if (!w) dy_tape_damaged();
    return strtoll(w, NULL, 10);
}
static double dy_tape_num(void) {
    char *w = dy_tape_word();
    if (!w) dy_tape_damaged();
    return strtod(w, NULL);
}
static DY_COLD void dy_tape_other(const char *then, bool whole, long long i, double d) {
    char now[40], all[480];
    if (whole) snprintf(now, sizeof now, "%lld", i);
    else snprintf(now, sizeof now, "%.15g", d);
    if (dy_tape_kind == 'm') snprintf(all, sizeof all, "the recorded run gave `%s` %s, and this program gives it %s", dy_tape_name, then, now);
    else snprintf(all, sizeof all, "the recorded run asked `%s` with %s, and this program asks it with %s", dy_tape_name, then, now);
    dy_tape_report(false, all);
}
// A value that goes out: it has to be the one that went out then.
static void dy_tape_same_int(long long v) {
    char *w = dy_tape_word();
    if (!w) dy_tape_damaged();
    if (strtoll(w, NULL, 10) != v) dy_tape_other(w, true, v, 0);
}
static void dy_tape_same_num(double v) {
    char *w = dy_tape_word();
    if (!w) dy_tape_damaged();
    double r = strtod(w, NULL);
    if (!(r == v || (r != r && v != v))) dy_tape_other(w, false, 0, v);
}
static void dy_tape_done(void) {
    dy_tape_steps++;
    dy_tape_next();
}
static double dy_tape_clock(void) {
    dy_tape_want('t', "");
    dy_tape_time = (double)dy_tape_n * 1e-9;
    dy_tape_done();
    return dy_tape_time;
}
#ifdef DY_MOTORS
static void dy_tape_look(void) {
    if (!dy_tape_mine) return;
    dy_looks++;
    if (dy_tape_kind == 'c' && dy_tape_n == dy_looks) {
        dy_tape_done();
        dy_check();
    } else if (dy_tape_kind == 'S' && dy_looks > dy_tape_n) {
        dy_tape_over('c', "");
    }
}
#endif
static void dy_tape_exit(void) {
    if (dy_tape_kind == 'E' || dy_tape_kind == 0) dy_tape_report(true, "");
    dy_tape_apart('E', "");
}
static void dy_tape_begin(void) {
    const char *from = getenv("DYNO_REPLAY");
    dy_tape = from ? fopen(from, "rb") : NULL;
    if (!dy_tape) {
        fprintf(stderr, "can't read the recording. `dyno replay program.dy run.rec` plays one\n");
        exit(2);
    }
    dy_tape_mine = true;
    dy_tape_next();
    atexit(dy_tape_exit);
}
#endif

#ifdef DY_MOTORS
static void dy_motors_off(bool crash); // the generated code has these six
static void dy_motors_pause(void);
static bool dy_motors_busy(void);
static void dy_motors_check(void);
static bool dy_motors_on(void);
static void dy_motors_reset(void);
static volatile bool dy_due; // it is time to look at the rules again
static volatile bool dy_ended, dy_finished;
static bool dy_checking;

// On Windows another thread turns the motors off when the program is stuck or
// closed. The main thread then stops at the next motor, and a driver that is in
// the middle of a command gets a moment to finish it.
#if defined(_WIN32) && !defined(DY_HOST_CLOCK)
#define DY_FENCE() MemoryBarrier()
#define DY_PARK() do { if (dy_giving_up && GetCurrentThreadId() == dy_main_id) Sleep(INFINITE); } while (0)
static DWORD dy_main_id;
static volatile LONG dy_giving_up;
static volatile bool dy_was_stuck; // then its driver had time enough
static void dy_wait_for_driver(double most) {
    if (GetCurrentThreadId() == dy_main_id || dy_was_stuck) return;
    for (double end = dy_clock() + most; dy_motors_busy() && dy_clock() < end;) Sleep(1);
}
#elif !defined(_WIN32) && !defined(DY_HOST_CLOCK)
// Elsewhere a signal does it on the thread of the program. Another thread does
// it only when that one keeps signals away from itself.
#define DY_FENCE() __sync_synchronize()
#define DY_PARK()
static void dy_wait_for_driver(double most);
#else
#define DY_FENCE()
#define DY_PARK()
static void dy_wait_for_driver(double most) { (void)most; }
#endif
// A program that is paused with Ctrl+Z goes on later. Its motors got their
// `off` values, and a call that was on its way to a driver has to know of it.
#if !defined(_WIN32) && !defined(DY_BARE)
static volatile sig_atomic_t dy_pauses;
#define DY_PAUSES dy_pauses
#else
#define DY_PAUSES 0
#endif

/// Gives every motor that was used its `off` value, however the program ends.
/// Some want it only after a crash. If one of them gets stuck or crashes, this
/// runs again and goes on with the next one.
static void dy_shut_down(bool crash) {
    if (dy_finished) return;
    DY_PARK();
    dy_ended = true;
    DY_FENCE();
    dy_motors_off(crash);
    dy_finished = true;
}

#if !defined(_WIN32) && !defined(DY_HOST_CLOCK) && !defined(DY_REPLAY)
static void dy_keep(void);
#define DY_KEEP() dy_keep()
#else
#define DY_KEEP()
#endif

static void dy_check(void) {
    if (!dy_checking) DY_PARK();
    if (dy_checking || dy_ended) return;
    dy_checking = true;
    DY_KEEP();
    dy_motors_check();
    dy_checking = false;
    dy_due = false;
}

static void dy_at_exit(void) { dy_shut_down(true); } // C code called `exit`

#ifdef DY_HOST_CLOCK
extern double dyno_now(void);
static double dy_host_now(void);
static double dy_next_look;
static void dy_look(void) {
    double t = dy_host_now();
    if (t < dy_next_look && dy_next_look - t <= 0.005) return;
    dy_next_look = t + 0.005;
    if (dy_motors_on()) dy_check();
}
#ifdef DY_BARE
// The firmware calls `dyno_tick` from a timer interrupt. That does the work of
// the watcher thread: it says when it is time to look at the rules, and turns
// the motors off when the program doesn't come round to it. Without the calls
// the program asks the clock at every look, and nothing notices that it is stuck.
static volatile bool dy_ticks;
static const char dy_stuck_text[] = "stopped: a motor was on, and the program was stuck for a tenth of a second\n";
#define DY_LOOK() do { if (!dy_ticks) dy_look(); else if (dy_due) dy_check(); } while (0)
#else
#define DY_LOOK() dy_look()
#endif
static void dy_watch(void) {}
#else
static void dy_stuck(void);
#ifndef _WIN32
static void dy_unheard(double nap);
#endif

// Asks for a look at the rules every 5 ms. A program that doesn't come round to
// it is stuck, maybe in C code, and is stopped from here.
static void *dy_watcher(void *arg) {
    double last = dy_clock(), waited = 0;
#ifdef DY_REPLAY
    return arg; // a replay isn't stuck, however long it takes
#endif
    for (;;) {
        dy_nap(0.005);
        // the computer may have been asleep, so a long nap counts only in part
        double s = dy_clock(), nap = s - last < 0.03 ? s - last : 0.03;
        last = s;
#ifndef _WIN32
        dy_unheard(nap);
#endif
        if (dy_finished || !(dy_ended || dy_motors_on()) || !dy_due) {
            waited = 0;
            dy_due = true;
        } else if ((waited += nap) > 0.08) {
            waited = 0;
            dy_stuck();
        }
    }
    return arg;
}
static const char dy_stuck_text[] = "stopped: a motor was on, and the program was stuck for a tenth of a second\n";
#ifndef _WIN32
#include <pthread.h>
#include <unistd.h>
static pthread_t dy_main;
static volatile sig_atomic_t dy_stuck_here; // this watcher said so, and not another library's
// The thread of the program may keep signals away from itself, as some drivers
// do around their work, and hang there. Then what is sent to it never arrives.
// After 20 ms another thread does what it would have done.
static volatile sig_atomic_t dy_sent;  // went to the thread of the program and is not taken yet, or below zero: another thread did it
static volatile sig_atomic_t dy_deaf;  // that thread doesn't take signals, so any thread does the work
static volatile sig_atomic_t dy_acted; // how often a handler has done its work

// A signal has come to this thread. False if it is one that was sent on to the
// thread of the program, took too long, and has been dealt with elsewhere.
static bool dy_take_it(int s) {
    if (pthread_equal(pthread_self(), dy_main) && __sync_val_compare_and_swap(&dy_sent, s, 0) == -s) {
        dy_sent = 0;
        return false;
    }
    dy_acted++;
    return true;
}

static void dy_tell(int s) {
    dy_sent = s;
    pthread_kill(dy_main, s);
}
static void *dy_stand_in(void *arg) {
    int s = (int)(intptr_t)arg, n = dy_acted;
    sigset_t none;
    sigemptyset(&none);
    // One that waits for the whole program arrives here. Every signal is let
    // in, and not that one alone: a handler of the program's own runs on this
    // thread after Dyno's, and what it raises has to arrive too.
    pthread_sigmask(SIG_SETMASK, &none, NULL);
    if (dy_acted == n) pthread_kill(pthread_self(), s);
    return NULL;
}
static void dy_stand_in_for(int s) {
    pthread_t t;
    dy_deaf = 1;
    if (pthread_create(&t, NULL, dy_stand_in, (void *)(intptr_t)s) != 0) dy_stand_in((void *)(intptr_t)s);
    else pthread_detach(t);
}
static void dy_stuck(void) {
    dy_stuck_here = 1;
    if (dy_deaf) dy_stand_in_for(SIGXCPU);
    else dy_tell(SIGXCPU);
}
static void dy_unheard(double nap) {
    static double waited;
    int s = dy_sent;
    if (s <= 0) {
        waited = 0;
        return;
    }
    if ((waited += nap) < 0.018) return;
    waited = 0;
    if (__sync_bool_compare_and_swap(&dy_sent, s, -s)) dy_stand_in_for(s);
}
// A driver that is in the middle of a command on the thread of the program
// gets a moment to finish it. That thread itself has nothing to wait for.
static void dy_wait_for_driver(double most) {
    if (!dy_deaf || dy_stuck_here || pthread_equal(pthread_self(), dy_main)) return;
    for (double end = dy_clock() + most; dy_motors_busy() && dy_clock() < end;) dy_nap(0.001);
}
static void dy_watch(void) {
    sigset_t all, old;
    pthread_t t;
    dy_main = pthread_self();
    sigfillset(&all);
    pthread_sigmask(SIG_SETMASK, &all, &old);
    if (pthread_create(&t, NULL, dy_watcher, NULL) != 0) {
        fprintf(stderr, "can't watch over the motors, so the program doesn't start\n");
        exit(1);
    }
    pthread_sigmask(SIG_SETMASK, &old, NULL);
}
#endif
#ifdef DY_PARALLEL
DY_LOCAL bool dy_helper; // only the main thread looks at the rules
#endif
#if defined(DY_REPLAY)
#define DY_LOOK() dy_tape_look()
#elif defined(DY_RECORD)
// the watcher asks for a look whenever it likes, so the recording says at which round it came
#define DY_LOOK() do { if (dy_tape_mine) { dy_looks++; if (dy_due) { dy_rec_look(); dy_check(); } } } while (0)
#elif defined(DY_PARALLEL)
#define DY_LOOK() do { if (dy_due && !dy_helper) dy_check(); } while (0)
#else
#define DY_LOOK() do { if (dy_due) dy_check(); } while (0)
#endif
#endif

#if defined(_WIN32) && !defined(DY_HOST_CLOCK)
// Windows has no signals that reach a stuck thread, so others turn the motors
// off. They exist from the start: a stuck thread may hold a lock that new threads
// need. Freezing the main thread isn't a way out, as it may hold the lock of a
// driver.
static HANDLE dy_help;

static DWORD WINAPI dy_helper_thread(LPVOID arg) {
    (void)arg;
    WaitForSingleObject(dy_help, INFINITE);
    dy_shut_down(true);
    return 0;
}
static DWORD WINAPI dy_watcher_thread(LPVOID arg) {
    dy_watcher(arg);
    return 0;
}
static void dy_give_up(DWORD code) {
    if (InterlockedExchange(&dy_giving_up, 1)) Sleep(INFINITE);
    // one helper after another, in case a motor gets stuck again
    for (int i = 0; i < 8 && !dy_finished; i++) {
        ReleaseSemaphore(dy_help, 1, NULL);
        for (double end = dy_clock() + 0.09; !dy_finished && dy_clock() < end;) Sleep(1);
    }
    dy_wait_for_driver(0.09);
    TerminateProcess(GetCurrentProcess(), code);
}
// The main thread crashed, and can do it itself. The watcher helps if it can't.
static void dy_crash(DWORD code) {
    if (GetCurrentThreadId() != dy_main_id) dy_give_up(code);
    dy_shut_down(true);
    TerminateProcess(GetCurrentProcess(), code);
}
static void dy_stuck(void) {
    DWORD n;
    dy_was_stuck = true;
    WriteFile(GetStdHandle(STD_ERROR_HANDLE), dy_stuck_text, sizeof dy_stuck_text - 1, &n, NULL);
    dy_give_up(101);
}
static void dy_raised(int s) { dy_crash(128 + (DWORD)s); }
static LONG WINAPI dy_crashed(EXCEPTION_POINTERS *e) {
    dy_crash(e->ExceptionRecord->ExceptionCode);
    return EXCEPTION_CONTINUE_SEARCH;
}
static BOOL WINAPI dy_closed(DWORD event) { // Ctrl+C, or the window was closed
    (void)event;
    dy_give_up(130);
    return TRUE;
}
static void dy_begin(void) {
    ULONG room = 65536; // a program that recursed too deeply has none left
    SetThreadStackGuarantee(&room);
    dy_main_id = GetCurrentThreadId();
    bool ok = true;
    dy_help = CreateSemaphoreA(NULL, 0, 8, NULL);
    for (int i = 0; i < 8; i++) ok = ok && CreateThread(NULL, 0, dy_helper_thread, NULL, 0, NULL);
    HANDLE w = CreateThread(NULL, 0, dy_watcher_thread, NULL, 0, NULL);
    if (!ok || !dy_help || !w) {
        fprintf(stderr, "can't watch over the motors, so the program doesn't start\n");
        exit(1);
    }
    SetThreadPriority(w, THREAD_PRIORITY_TIME_CRITICAL);
    SetUnhandledExceptionFilter(dy_crashed);
    int all[] = {SIGINT, SIGTERM, SIGSEGV, SIGILL, SIGFPE, SIGABRT};
    for (int i = 0; i < 6; i++) signal(all[i], dy_raised);
    SetConsoleCtrlHandler(dy_closed, TRUE);
    atexit(dy_at_exit);
}
#elif defined(_WIN32)
static void dy_begin(void) { atexit(dy_at_exit); }
#elif defined(DY_BARE)
static void dy_begin(void) {}
void dyno_tick(void) {
    static double since = -1;
    dy_ticks = true;
    if (dy_finished || !(dy_ended || dy_motors_on()) || !dy_due) {
        dy_due = true;
        since = -1;
        return;
    }
    // the look that the last tick asked for is still open
    double t = dyno_now();
    if (since < 0 || t < since) since = t;
    if (t - since <= 0.08) return;
    dy_shut_down(true);
    dy_say(dy_stuck_text);
    dyno_halt();
    for (;;) {}
}
#else
#include <errno.h>
static struct sigaction dy_before[65]; // what was done with each signal before Dyno took it
static bool dy_mine[65];               // the signals that Dyno has taken
static bool dy_begun;
static volatile sig_atomic_t dy_reached;

// A second Dyno library in the program takes the same signals. Each knows the
// handlers of the others by what they keep away while they run: two signals
// that nothing waits for.
static void dy_handler(struct sigaction *a, void (*f)(int), int flags) {
    memset(a, 0, sizeof *a);
    a->sa_handler = f;
    a->sa_flags = SA_ONSTACK | SA_NODEFER | flags;
    sigemptyset(&a->sa_mask);
    sigaddset(&a->sa_mask, SIGURG);
    sigaddset(&a->sa_mask, SIGWINCH);
}
static bool dy_of_dyno(const struct sigaction *a) {
    if (a->sa_handler == SIG_DFL || a->sa_handler == SIG_IGN) return false;
    if ((a->sa_flags & (SA_ONSTACK | SA_NODEFER | SA_SIGINFO)) != (SA_ONSTACK | SA_NODEFER)) return false;
    return sigismember(&a->sa_mask, SIGURG) == 1 && sigismember(&a->sa_mask, SIGWINCH) == 1 && sigismember(&a->sa_mask, SIGINT) == 0
        && sigismember(&a->sa_mask, SIGTERM) == 0 && sigismember(&a->sa_mask, SIGCHLD) == 0;
}

// The program did something wrong itself. The other signals come from outside.
static bool dy_fault(int s) {
#ifdef SIGEMT
    if (s == SIGEMT) return true;
#endif
#ifdef SIGSTKFLT
    if (s == SIGSTKFLT) return true;
#endif
    return s == SIGSEGV || s == SIGBUS || s == SIGILL || s == SIGFPE || s == SIGABRT || s == SIGTRAP || s == SIGSYS;
}

// The motors are off, and the signal goes on to what was there before Dyno.
// A second time it ends the program.
static void dy_pass_on(int s) {
    struct sigaction next = dy_before[s];
    memset(&dy_before[s], 0, sizeof dy_before[s]);
    dy_before[s].sa_handler = SIG_DFL;
    sigaction(s, &next, NULL);
    raise(s);
#ifndef DY_LIB
    signal(s, SIG_DFL); // a handler that C code had put there came back
    raise(s);
#endif
}

static void dy_killed(int s) {
    if (s < 0) {
        // another Dyno library asks whether a signal that it gets comes on to this one
        int of = -s % 256;
        dy_reached = 1;
        if (-s / 256 < 16 && of < 65 && dy_of_dyno(&dy_before[of])) dy_before[of].sa_handler(s - 256);
        return;
    }
#ifndef DY_HOST_CLOCK
    if (!dy_deaf && !pthread_equal(pthread_self(), dy_main)) {
#ifdef DY_LIB
        // Ctrl+C and its kind come to any thread of the program around the
        // library, and that thread has to go on: the program may have its own
        // way to end. Once the motors are off, the thread that called the
        // library may be gone, so the signal goes straight on to the program.
        if (s != SIGXCPU && !dy_fault(s)) {
            if (dy_finished) dy_pass_on(s);
            else dy_tell(s);
            return;
        }
#endif
        dy_tell(s);
        for (;;) pause();
    }
    if (!dy_take_it(s)) {
#ifdef DY_LIB
        return;
#else
        for (;;) pause(); // the thread that does it ends the program
#endif
    }
    static bool told;
    if (s == SIGXCPU && dy_stuck_here && !told) {
        told = true;
        if (write(2, dy_stuck_text, sizeof dy_stuck_text - 1) < 0) told = true;
    }
#endif
#ifdef DY_RECORD
    dy_rec_stop(s == SIGXCPU ? "stuck" : dy_fault(s) ? "crash" : "outside");
#endif
    dy_shut_down(true);
#ifdef DY_RECORD
    dy_rec_exit();
#endif
#ifdef DY_ROS
    // A default action ends the node before its timer can send the off
    // values. Ask the executor to send them before passing the signal on.
    if (s == SIGXCPU || dy_fault(s) || dy_before[s].sa_handler == SIG_DFL) {
        extern void DY_API(flush)(void);
        DY_API(flush)();
    }
#endif
    if (s == SIGXCPU) {
#ifdef DY_LIB
        // A second Dyno library in this process took the signal over from the
        // first. The motors of that one are still on, so it goes on to it.
        if (dy_before[s].sa_handler != SIG_DFL && dy_before[s].sa_handler != SIG_IGN) dy_pass_on(s);
#endif
        _Exit(101);
    }
    dy_pass_on(s);
}

// Ctrl+Z, or a terminal that stops a program in the background. The motors get
// their `off` values first. The program stops in here, and goes on when it is
// continued.
static void dy_paused(int s) {
    int err = errno;
    if (s < 0) return;
#ifndef DY_HOST_CLOCK
    if (!dy_deaf && !pthread_equal(pthread_self(), dy_main)) {
        dy_tell(s);
        errno = err;
        return;
    }
    if (!dy_take_it(s)) {
        errno = err;
        return;
    }
#endif
    dy_pauses++;
    if (!dy_finished) {
#ifdef DY_RECORD
        dy_rec_stop("outside"); // a recording ends where the run was paused
#endif
        dy_motors_pause();
#ifdef DY_RECORD
        dy_rec_exit();
        close(dy_rec_fd);
        dy_rec_fd = -1;
#endif
    }
    struct sigaction mine;
    sigaction(s, &dy_before[s], &mine);
    raise(s);
    sigaction(s, &mine, NULL);
    errno = err;
}

// Dyno takes a signal that would end or stop the program with the motors on.
// The first ones it takes always. The others only as long as nothing else was
// done with them, as they have more uses than ending a program.
static void dy_take(int s, void (*f)(int), bool always) {
    struct sigaction was, a;
    if (s <= 0 || s >= 65 || sigaction(s, NULL, &was) != 0) return;
    if (!always && was.sa_handler != SIG_DFL && !dy_of_dyno(&was)) return;
#ifdef DY_LIB
    if (was.sa_handler == SIG_IGN) return;
#else
    if (always) {
        memset(&was, 0, sizeof was);
        was.sa_handler = SIG_DFL;
    }
#endif
    dy_before[s] = was;
    dy_handler(&a, f, f == dy_paused ? SA_RESTART : 0);
    sigaction(s, &a, NULL);
    dy_mine[s] = true;
}

#if !defined(DY_HOST_CLOCK) && !defined(DY_REPLAY)
// C code may put a handler of its own where Dyno's was, and then Ctrl+C would
// leave the motors on. Dyno's goes back, and the other one runs after it.
static void dy_keep(void) {
    static const int asked[] = {SIGINT, SIGTERM, SIGHUP, SIGQUIT, SIGTSTP};
    if (!dy_begun) return;
#ifndef DY_LIB
    // Or it keeps them away from this thread and never lets them in again. The
    // program around a library may want that, and has other threads for them.
    if (dy_motors_on()) {
        sigset_t now, open;
        bool any = false;
        pthread_sigmask(SIG_SETMASK, NULL, &now);
        sigemptyset(&open);
        for (int i = 0; i < 5; i++) {
            if (!dy_mine[asked[i]] || sigismember(&now, asked[i]) != 1) continue;
            sigaddset(&open, asked[i]);
            any = true;
        }
        if (any) pthread_sigmask(SIG_UNBLOCK, &open, NULL);
    }
#endif
    for (int i = 0; i < 2; i++) {
        int s = asked[i];
        struct sigaction now, a;
        if (sigaction(s, NULL, &now) != 0 || now.sa_handler == dy_killed || now.sa_handler == SIG_IGN) continue;
        if (dy_of_dyno(&now)) {
            // a second Dyno library took it later, and the signal comes here through it
            dy_reached = 0;
            now.sa_handler(-s);
            if (dy_reached) continue;
        }
        dy_before[s] = now;
        dy_handler(&a, dy_killed, 0);
        sigaction(s, &a, NULL);
        dy_mine[s] = true;
    }
}
#endif

static void dy_begin(void) {
    static char stack[65536]; // a program that recursed too deeply has none left
    stack_t st = {.ss_sp = stack, .ss_size = sizeof stack};
    sigaltstack(&st, NULL);
    static const int first[] = {SIGINT, SIGTERM, SIGHUP, SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGABRT, SIGXCPU};
    static const int more[] = {
        SIGQUIT, SIGPIPE, SIGALRM, SIGUSR1, SIGUSR2, SIGVTALRM, SIGPROF, SIGXFSZ, SIGTRAP, SIGSYS,
#ifdef SIGEMT
        SIGEMT,
#endif
#ifdef SIGSTKFLT
        SIGSTKFLT,
#endif
#ifdef SIGPWR
        SIGPWR,
#endif
#if defined(__linux__) && defined(SIGIO)
        SIGIO,
#endif
    };
    static const int stops[] = {SIGTSTP, SIGTTIN, SIGTTOU};
    for (size_t i = 0; i < sizeof first / sizeof *first; i++) dy_take(first[i], dy_killed, true);
    for (size_t i = 0; i < sizeof more / sizeof *more; i++) dy_take(more[i], dy_killed, false);
#if defined(__linux__) && defined(SIGRTMIN)
    for (int s = SIGRTMIN; s <= SIGRTMAX; s++) dy_take(s, dy_killed, false);
#endif
    for (size_t i = 0; i < sizeof stops / sizeof *stops; i++) dy_take(stops[i], dy_paused, false);
    dy_begun = true;
    atexit(dy_at_exit);
    dy_watch();
}
#endif
#else
static void dy_begin(void) {}
static void dy_shut_down(bool crash) { (void)crash; }
#ifdef DY_BARE
void dyno_tick(void) {}
#endif
#endif

#ifdef DY_BARE
static DY_COLD void dy_stop(void) {
    dy_shut_down(true);
    dyno_halt();
    for (;;) {}
}

// A serial port is slow, so the motors are off before the message goes out.
static DY_COLD void dy_panic_str(const char *loc, dy_str s) {
    dy_shut_down(true);
    dy_say("panic at ");
    dy_say(loc);
    dy_say(": ");
    dy_put(s.p, s.len);
    dy_say("\n");
    dy_stop();
}

static DY_COLD void dy_panic(const char *loc, const char *msg) {
    dy_panic_str(loc, DY_LIT(msg, (int64_t)strlen(msg)));
}
#else
#ifdef DY_SIM
// Built for a simulator, the program is called from Python and its motors are
// Python functions. What stops it doesn't end Python: it goes back to the call
// that Python made, with its message, after the motors got their `off` values.
#include <stdarg.h>
// On Windows `longjmp` lets the system unwind the stack, and in optimised code
// that Python called that fails. Without a frame to unwind to it only jumps,
// and between the two ends there is nothing but C code of the program.
#if defined(_WIN32) && defined(__x86_64__)
#define DY_SIM_SET(b) _setjmp((b), NULL)
#else
#define DY_SIM_SET(b) setjmp(b)
#endif
static jmp_buf *dy_sim_back; // that call, while the program is inside it
static int dy_sim_how;       // what stopped the program, and 1 is a panic
static char dy_sim_text[2048];
static void dy_sim_say(const char *form, ...) {
    size_t n = strlen(dy_sim_text);
    va_list a;
    va_start(a, form);
    if (dy_sim_how <= 1) vsnprintf(dy_sim_text + n, sizeof dy_sim_text - n, form, a);
    va_end(a);
    if (!dy_sim_how) dy_sim_how = 1;
}
#define DY_SAY(...) dy_sim_say(__VA_ARGS__)
#else
#define DY_SAY(...) fprintf(stderr, __VA_ARGS__)
#endif

static DY_COLD void dy_stop(void) {
    if (dy_catch) longjmp(*dy_catch, 1);
#ifdef DY_RECORD
    dy_rec_how = "end panic";
#endif
    dy_shut_down(true);
    if (dy_testing) longjmp(dy_test_exit, 1);
#ifdef DY_SIM
    if (dy_sim_back) longjmp(*dy_sim_back, 1);
    fputs(dy_sim_text, stderr); // nobody is there to raise it
#endif
    exit(101);
}

static DY_COLD void dy_panic(const char *loc, const char *msg) {
    if (!DY_FIRST()) dy_stop();
    fflush(stdout);
    DY_SAY("%s%s: %s\n", dy_testing ? "  " : "panic at ", loc, msg);
    dy_stop();
}

static DY_COLD void dy_panic_str(const char *loc, dy_str s) {
    if (!DY_FIRST()) dy_stop();
    fflush(stdout);
    DY_SAY("%s%s: %.*s\n", dy_testing ? "  " : "panic at ", loc, (int)s.len, s.p);
    dy_stop();
}
#endif

#ifdef DY_BARE
// Only the firmware knows where the stack ends. Until it says so, nothing looks
// at how deep the program is.
static char *dy_stack_end;
static char *dy_deep_at;
void dyno_stack(void *lowest) {
    dy_stack_end = lowest;
    dy_deep_at = (char *)UINTPTR_MAX; // ask again
}
#endif

#ifdef DY_RECURSES
// A function that calls itself first looks at how much of the stack is left, so
// one that never stops ends with a message and not with a crash.
#ifndef DY_STACK_ROOM // for the message, and for turning the motors off
#ifdef DY_BARE
#define DY_STACK_ROOM 1024
#else
#define DY_STACK_ROOM (256 << 10)
#endif
#endif
#if defined(DY_BARE)
static char *dy_stack_low(void) { return dy_stack_end; }
#elif defined(_WIN32)
static char *dy_stack_low(void) {
    MEMORY_BASIC_INFORMATION m;
    return VirtualQuery(__builtin_frame_address(0), &m, sizeof m) ? (char *)m.AllocationBase : NULL;
}
#elif defined(__APPLE__)
#include <pthread.h>
static char *dy_stack_low(void) {
    pthread_t t = pthread_self();
    return (char *)pthread_get_stackaddr_np(t) - pthread_get_stacksize_np(t);
}
#elif defined(__linux__)
#include <pthread.h>
static char *dy_stack_low(void) {
    pthread_attr_t a;
    void *low = NULL;
    size_t size;
    if (pthread_getattr_np(pthread_self(), &a)) return NULL;
    if (pthread_attr_getstack(&a, &low, &size)) low = NULL;
    pthread_attr_destroy(&a);
    return low;
}
#else
static char *dy_stack_low(void) { return NULL; } // not known here, so nothing is looked at
#endif
#ifndef DY_BARE
DY_LOCAL char *dy_deep_at = (char *)UINTPTR_MAX; // nobody has asked yet
#endif
// Asks again every time: a library may be called from another thread than before.
static __attribute__((noinline, cold)) void dy_deep(const char *loc, const char *msg) {
    char *low = dy_stack_low();
    dy_deep_at = low ? low + DY_STACK_ROOM : NULL;
    if (low && (char *)__builtin_frame_address(0) < dy_deep_at) dy_panic(loc, msg);
}
// Where the stack is now. Asking for the frame would make every call set one up,
// also the ones that return at once.
#if defined(__aarch64__)
#define DY_SP(p) __asm__("mov %0, sp" : "=r"(p))
#elif defined(__x86_64__)
#define DY_SP(p) __asm__("mov %%rsp, %0" : "=r"(p))
#else
#define DY_SP(p) (p = (char *)__builtin_frame_address(0))
#endif
#define DY_DEEP(loc, msg) do { char *sp_; DY_SP(sp_); if (__builtin_expect(sp_ < dy_deep_at, 0)) dy_deep(loc, msg); } while (0)
#endif

// ---- memory ----

#ifndef __has_feature
#define __has_feature(x) 0
#endif
#if __has_feature(address_sanitizer) || defined(__SANITIZE_ADDRESS__)
#include <sanitizer/asan_interface.h>
#define DY_CLOSE(p, n) ASAN_POISON_MEMORY_REGION(p, n)
#define DY_OPEN(p, n) ASAN_UNPOISON_MEMORY_REGION(p, n)
#else
#define DY_CLOSE(p, n) ((void)0)
#define DY_OPEN(p, n) ((void)0)
#endif

// Inside `arena { }` memory comes from large chunks, and nothing is freed until
// the block ends. The checker makes sure that no value crosses its border.
#ifndef DY_CHUNK
#ifdef DY_BARE
#define DY_CHUNK 1024
#else
#define DY_CHUNK (1 << 20)
#endif
#endif
typedef struct dy_chunk { struct dy_chunk *prev; int64_t size; } dy_chunk;
typedef struct { dy_chunk *chunk; char *top; } dy_mark;
DY_LOCAL dy_chunk *dy_chunks, *dy_spare;
DY_LOCAL char *dy_top, *dy_end;
DY_LOCAL int dy_arenas; // how many arenas we are in

static __attribute__((noinline)) void *dy_new_chunk(int64_t n) {
    dy_chunk *c = dy_spare;
    if (c && c->size >= n) {
        dy_spare = NULL;
    } else {
        int64_t size = dy_chunks ? dy_chunks->size * 2 : DY_CHUNK;
        if (size > 64 << 20) size = 64 << 20;
        if (size < n) size = n;
        c = malloc(sizeof *c + (size_t)size);
        DY_IF_NOT(c) dy_panic("memory", "out of memory");
        c->size = size;
        DY_CLOSE(c + 1, (size_t)size);
    }
    c->prev = dy_chunks;
    dy_chunks = c;
    dy_top = (char *)(c + 1) + n;
    dy_end = (char *)(c + 1) + c->size;
    return c + 1;
}

static inline void *dy_bump(int64_t size) {
    DY_IF_NOT(size <= INT64_MAX / 2) dy_panic("memory", "out of memory");
    int64_t n = (size + 15) & ~(int64_t)15;
    void *p = dy_top;
    if (dy_end - dy_top < n) p = dy_new_chunk(n);
    else dy_top += n;
    DY_OPEN(p, (size_t)size);
    return p;
}

static inline dy_mark dy_arena_in(void) {
    dy_arenas++;
    return (dy_mark){dy_chunks, dy_top};
}

static void dy_arena_out(dy_mark m) {
    while (dy_chunks != m.chunk) {
        dy_chunk *c = dy_chunks;
        dy_chunks = c->prev;
        DY_CLOSE(c + 1, (size_t)c->size);
        if (!dy_spare || dy_spare->size < c->size) {
            dy_chunk *old = dy_spare;
            dy_spare = c;
            c = old;
        }
        if (c) DY_OPEN(c + 1, (size_t)c->size);
        free(c);
    }
    dy_top = m.top;
    dy_end = m.chunk ? (char *)(m.chunk + 1) + m.chunk->size : NULL;
    if (m.chunk) DY_CLOSE(dy_top, (size_t)(dy_end - dy_top));
    dy_arenas--;
}

// The heap is kept out of the function that asks, which stays small: GCC
// measures a function before it copies it into another, or into itself.
static __attribute__((noinline)) void *dy_alloc_heap(int64_t bytes) {
    void *p = malloc((size_t)bytes);
    DY_IF_NOT(p) dy_panic("memory", "out of memory");
    dy_live++;
    return p;
}

static inline void *dy_alloc(int64_t n, int64_t size) {
    if (n <= 0) return NULL;
    DY_IF_NOT(n <= INT64_MAX / (size ? size : 1)) dy_panic("memory", "the list is too large");
    if (dy_arenas) return dy_bump(n * size + !size);
    return dy_alloc_heap(n * size + !size);
}

static void *dy_zeroed(int64_t n, int64_t size) {
    if (n <= 0) return NULL;
    if (dy_arenas) return memset(dy_alloc(n, size), 0, (size_t)(n * size));
    void *p = calloc((size_t)n, (size_t)size);
    DY_IF_NOT(p) dy_panic("memory", "out of memory");
    dy_live++;
    return p;
}

static void dy_free(void *p) {
    if (dy_arenas) return;
    if (p) dy_live--;
    free(p);
}

// Gives the new place back as a value, so that a list in a variable never has
// its address taken and can stay in registers.
typedef struct { void *p; int64_t cap; } dy_room;

static __attribute__((noinline)) dy_room dy_grow(void *p, int64_t cap, int64_t n, int64_t size) {
    DY_IF_NOT(n <= INT64_MAX / (size ? size : 1)) dy_panic("memory", "the list is too large");
    if (dy_arenas) {
        int64_t have = (cap * size + 15) & ~(int64_t)15, want = (n * size + 15) & ~(int64_t)15;
        if (p && (char *)p + have == dy_top && want - have <= dy_end - dy_top) {
            dy_top += want - have;
            DY_OPEN(p, (size_t)(n * size));
            return (dy_room){p, n};
        }
        void *q = dy_alloc(n, size);
        if (p) memcpy(q, p, (size_t)(cap * size));
        return (dy_room){q, n};
    }
    void *q = realloc(p, (size_t)(n * size) + !size);
    DY_IF_NOT(q) dy_panic("memory", "out of memory");
    if (!p) dy_live++;
    return (dy_room){q, n};
}

static DY_COLD void dy_bad_index(int64_t i, int64_t n, const char *loc) {
    char b[96] = "index ";
    int k = 6 + dy_int_text(b + 6, i < 0 ? 0 - (uint64_t)i : (uint64_t)i, i < 0);
    memcpy(b + k, " is outside a list of ", 22);
    k += 22 + dy_int_text(b + k + 22, (uint64_t)n, false);
    b[k] = 0;
    dy_panic(loc, b);
}

static inline int64_t dy_ix(int64_t i, int64_t n, const char *loc) {
    DY_IF_NOT((uint64_t)i < (uint64_t)n) dy_bad_index(i, n, loc);
    return i;
}

// ---- numbers ----

#ifdef DY_CHECKED
#define DY_ARITH(T, K, OP, name, sym) \
    static inline T dy_##name##_##K(T a, T b, const char *loc) { \
        T r; \
        DY_IF_NOT(!__builtin_##name##_overflow(a, b, &r)) dy_panic(loc, "the result of `" sym "` is too large for its type"); \
        return r; \
    }
#else
#define DY_ARITH(T, K, OP, name, sym) \
    static inline T dy_##name##_##K(T a, T b, const char *loc) { \
        (void)loc; \
        return (T)((uint64_t)a OP (uint64_t)b); \
    }
#endif

#define DY_ORDER(T, K) \
    static inline T dy_min_##K(T a, T b) { return b < a ? b : a; } \
    static inline T dy_max_##K(T a, T b) { return b > a ? b : a; } \
    static inline bool dy_inside_##K(T v, T lo, T hi) { return v >= lo && v <= hi; } \
    static inline T dy_clamp_##K(T v, T lo, T hi, const char *loc) { \
        DY_IF_NOT(v == v) dy_panic(loc, "this is not a number, so it can't be limited"); \
        return v < lo ? lo : v > hi ? hi : v; \
    } \
    static inline T dy_in_range_##K(T v, T lo, T hi, const char *loc) { \
        DY_IF_NOT(v >= lo && v <= hi) dy_panic(loc, "a value left its range"); \
        return v; \
    }

#define DY_INT(T, K, BITS, MIN) \
    DY_ARITH(T, K, +, add, "+") \
    DY_ARITH(T, K, -, sub, "-") \
    DY_ARITH(T, K, *, mul, "*") \
    DY_ORDER(T, K) \
    static inline T dy_div_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b != 0) dy_panic(loc, "division by zero"); \
        DY_IF_NOT(!(MIN != 0 && b == (T)-1 && a == (T)MIN)) dy_panic(loc, "the result of `/` is too large for its type"); \
        return (T)(a / b); \
    } \
    static inline T dy_rem_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b != 0) dy_panic(loc, "division by zero"); \
        if (MIN != 0 && b == (T)-1) return 0; \
        return (T)(a % b); \
    } \
    static inline T dy_shl_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b >= 0 && b < BITS) dy_panic(loc, "a shift is larger than the number"); \
        return (T)((uint64_t)a << b); \
    } \
    static inline T dy_shr_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b >= 0 && b < BITS) dy_panic(loc, "a shift is larger than the number"); \
        return (T)(a >> b); \
    }

DY_INT(int8_t, i8, 8, INT8_MIN)
DY_INT(int16_t, i16, 16, INT16_MIN)
DY_INT(int32_t, i32, 32, INT32_MIN)
DY_INT(int64_t, i64, 64, INT64_MIN)
DY_INT(uint8_t, u8, 8, 0)
DY_INT(uint16_t, u16, 16, 0)
DY_INT(uint32_t, u32, 32, 0)
DY_INT(uint64_t, u64, 64, 0)
DY_ORDER(double, f64)
DY_ORDER(float, f32)

static inline int64_t dy_fit_i(int64_t v, int64_t lo, uint64_t hi, const char *loc) {
    DY_IF_NOT(v >= lo && (v < 0 || (uint64_t)v <= hi)) dy_panic(loc, "this number doesn't fit in the new type");
    return v;
}
static inline uint64_t dy_fit_u(uint64_t v, uint64_t hi, const char *loc) {
    DY_IF_NOT(v <= hi) dy_panic(loc, "this number doesn't fit in the new type");
    return v;
}
// `x to unit`. A measurement is kept in the unit it is built on, so the way back
// is a division, and `30deg` came back as 29.999999999999996. A result that is a
// whole number apart from that last digit is the whole number.
static inline double dy_to(double v, double k) {
    double q = v / k, r = round(q);
    return fabs(q - r) <= fabs(r) * 4.440892098500626e-16 ? r : q;
}
// A turn can be written as four numbers, x, y, z and w, as ROS has it. Together
// they are 1 long. A message that nobody filled in is four zeros, and that is no
// turn at all.
static inline bool dy_turn_ok(double x, double y, double z, double w) {
    double n = x * x + y * y + z * z + w * w;
    return n > 0.98 * 0.98 && n < 1.02 * 1.02;
}
// What the nine numbers of a turn are made with.
static inline double dy_turn_scale(double x, double y, double z, double w, const char *loc) {
    if (!dy_turn_ok(x, y, z, w)) dy_panic(loc, "these four numbers are no turn: together they have to be 1 long");
    return 2.0 / (x * x + y * y + z * z + w * w);
}
// The way from one frame to another goes to C as seven numbers: where the frame
// is, x, y and z, and how it is turned, x, y, z and w. Inside, the turn is nine
// numbers, row by row, and then the place.
static inline bool dy_way_in(const double c[7], double m[12]) {
    double x = c[3], y = c[4], z = c[5], w = c[6];
    if (!dy_turn_ok(x, y, z, w) || !(isfinite(c[0]) && isfinite(c[1]) && isfinite(c[2]))) return false;
    double s = 2.0 / (x * x + y * y + z * z + w * w);
    m[0] = 1.0 - s * (y * y + z * z), m[1] = s * (x * y - z * w), m[2] = s * (x * z + y * w);
    m[3] = s * (x * y + z * w), m[4] = 1.0 - s * (x * x + z * z), m[5] = s * (y * z - x * w);
    m[6] = s * (x * z - y * w), m[7] = s * (y * z + x * w), m[8] = 1.0 - s * (x * x + y * y);
    m[9] = c[0], m[10] = c[1], m[11] = c[2];
    return true;
}
static inline void dy_way_out(const double m[12], double c[7]) {
    double t = m[0] + m[4] + m[8], x, y, z, w;
    // from the largest of the four, so that nothing small is divided by
    if (t > 0.0) {
        double s = sqrt(t + 1.0) * 2.0;
        w = s / 4.0, x = (m[7] - m[5]) / s, y = (m[2] - m[6]) / s, z = (m[3] - m[1]) / s;
    } else if (m[0] > m[4] && m[0] > m[8]) {
        double s = sqrt(1.0 + m[0] - m[4] - m[8]) * 2.0;
        w = (m[7] - m[5]) / s, x = s / 4.0, y = (m[1] + m[3]) / s, z = (m[2] + m[6]) / s;
    } else if (m[4] > m[8]) {
        double s = sqrt(1.0 + m[4] - m[0] - m[8]) * 2.0;
        w = (m[2] - m[6]) / s, x = (m[1] + m[3]) / s, y = s / 4.0, z = (m[5] + m[7]) / s;
    } else {
        double s = sqrt(1.0 + m[8] - m[0] - m[4]) * 2.0;
        w = (m[3] - m[1]) / s, x = (m[2] + m[6]) / s, y = (m[5] + m[7]) / s, z = s / 4.0;
    }
    c[0] = m[9], c[1] = m[10], c[2] = m[11], c[3] = x, c[4] = y, c[5] = z, c[6] = w;
}
static inline double dy_fit_f(double v, double lo, double hi, const char *loc) {
    DY_IF_NOT((v >= lo || v > lo - 1.0) && v < hi + 1.0) dy_panic(loc, "this number doesn't fit in the new type");
    return v;
}

// Floats are added in eight lanes, so the last digits can differ from a loop
// that adds them one by one. The result is the same on every machine.
#define DY_TOTAL(T, K) \
    static T dy_sum_##K(const T *p, int64_t n, const char *loc) { \
        T s[8] = {0}, r = 0; \
        int64_t i = 0; \
        for (; i + 8 <= n; i += 8) for (int k = 0; k < 8; k++) s[k] += p[i + k]; \
        for (; i < n; i++) r += p[i]; \
        for (int k = 0; k < 8; k++) r += s[k]; \
        return r; \
    } \
    static T dy_dot_##K(const T *p, int64_t n, const T *q, int64_t m, const char *loc) { \
        DY_IF_NOT(n == m) dy_panic(loc, "`dot` needs two lists of the same length"); \
        T s[8] = {0}, r = 0; \
        int64_t i = 0; \
        for (; i + 8 <= n; i += 8) for (int k = 0; k < 8; k++) s[k] += p[i + k] * q[i + k]; \
        for (; i < n; i++) r += p[i] * q[i]; \
        for (int k = 0; k < 8; k++) r += s[k]; \
        return r; \
    }
#define DY_COUNT(T, K) \
    static T dy_sum_##K(const T *p, int64_t n, const char *loc) { \
        T r = 0; \
        for (int64_t i = 0; i < n; i++) r = dy_add_##K(r, p[i], loc); \
        return r; \
    }
DY_TOTAL(double, f64)
DY_TOTAL(float, f32)
DY_COUNT(int8_t, i8)
DY_COUNT(int16_t, i16)
DY_COUNT(int32_t, i32)
DY_COUNT(int64_t, i64)
DY_COUNT(uint8_t, u8)
DY_COUNT(uint16_t, u16)
DY_COUNT(uint32_t, u32)
DY_COUNT(uint64_t, u64)

// ---- function values ----

// A function as a value: the C function, which takes `env` in front of its own
// values, what the value holds, and how that is copied and freed. One that
// holds nothing has no `env` and no table.
typedef struct { int64_t size; void (*copy)(void *to, const void *from); void (*drop)(void *env); } dy_fn_table;
typedef struct { void (*call)(void); void *env; const dy_fn_table *table; } dy_fn;

static inline dy_fn dy_fn_copy(const dy_fn *f) {
    dy_fn r = *f;
    if (f->env) {
        r.env = dy_alloc(1, f->table->size);
        if (f->table->copy) f->table->copy(r.env, f->env);
        else memcpy(r.env, f->env, (size_t)f->table->size);
    }
    return r;
}

static inline void dy_fn_drop(dy_fn *f) {
    if (!f->env || dy_arenas) return;
    if (f->table->drop) f->table->drop(f->env);
    dy_free(f->env);
}

// ---- text ----

static inline void dy_str_drop(dy_str *s) {
    if (s->cap) dy_free(s->p);
}

static dy_str dy_str_copy(const dy_str *s) {
    if (!s->cap) return *s;
    dy_str r = {dy_alloc(s->len + 1, 1), s->len, s->len + 1};
    memcpy(r.p, s->p, (size_t)s->len);
    return r;
}

static void dy_str_put(dy_str *b, const char *p, int64_t n) {
    if (n <= 0) return;
    if (b->len + n > b->cap) {
        int64_t cap = (b->len + n) * 2 + 16;
        char *q = dy_alloc(cap, 1);
        if (b->len) memcpy(q, b->p, (size_t)b->len);
        memcpy(q + b->len, p, (size_t)n); // p may point into the old text
        dy_str_drop(b);
        *b = (dy_str){q, b->len + n, cap};
        return;
    }
    memmove(b->p + b->len, p, (size_t)n);
    b->len += n;
}

static dy_str dy_str_join(dy_str a, dy_str b) {
    if (a.len + b.len == 0) return DY_LIT("", 0);
    dy_str r = {dy_alloc(a.len + b.len, 1), a.len + b.len, a.len + b.len};
    if (a.len) memcpy(r.p, a.p, (size_t)a.len);
    if (b.len) memcpy(r.p + a.len, b.p, (size_t)b.len);
    return r;
}

static dy_str dy_str_slice(dy_str s, int64_t a, int64_t b, const char *loc) {
    DY_IF_NOT(a >= 0 && a <= b && b <= s.len) dy_panic(loc, "this slice goes outside the text");
    dy_str r = {0};
    dy_str_put(&r, s.p + a, b - a);
    return r;
}

static inline bool dy_str_eq(dy_str a, dy_str b) {
    return a.len == b.len && (a.len == 0 || memcmp(a.p, b.p, (size_t)a.len) == 0);
}

static int dy_str_cmp(dy_str a, dy_str b) {
    int64_t n = a.len < b.len ? a.len : b.len;
    int c = n ? memcmp(a.p, b.p, (size_t)n) : 0;
    return c ? c : (a.len > b.len) - (a.len < b.len);
}

// ---- maps ----

// The pairs of a map stand in a row, in the order in which their keys came in.
// In front of the row is a table that says where each key is: a slot holds the
// place of a pair plus one, or 0 for nothing. Every pair starts with what its
// key hashes to, which always has its top bit set. A pair that was taken out
// keeps its place with a 0 there, until the row is written anew.
typedef struct { char *p; uint32_t *ix; int64_t len, used, cap; } dy_map;

static inline uint32_t dy_hash_int(uint64_t x) {
    x ^= x >> 33;
    x *= 0xff51afd7ed558ccdULL;
    x ^= x >> 33;
    x *= 0xc4ceb9fe1a85ec53ULL;
    x ^= x >> 33;
    return (uint32_t)x | 0x80000000u;
}

static uint32_t dy_hash_str(dy_str s) {
    uint64_t h = 0x9e3779b97f4a7c15ULL ^ (uint64_t)s.len, w;
    const char *p = s.p;
    int64_t n = s.len;
    for (; n >= 8; n -= 8, p += 8) {
        memcpy(&w, p, 8);
        h = (h ^ w) * 0xff51afd7ed558ccdULL;
        h ^= h >> 32;
    }
    if (n) {
        w = 0;
        memcpy(&w, p, (size_t)n);
        h = (h ^ w) * 0xff51afd7ed558ccdULL;
    }
    return dy_hash_int(h);
}

// Notes in the table where pair `i` is. There is always a free slot: the table
// has two for every pair the row can hold.
static inline void dy_map_link(dy_map *m, uint32_t h, int64_t i) {
    uint64_t mask = (uint64_t)m->cap * 2 - 1, s = h & mask;
    while (m->ix[s]) s = (s + 1) & mask;
    m->ix[s] = (uint32_t)i + 1;
}

// Writes the row anew, without the pairs that were taken out, with room for
// `least` pairs and for twice as many as it holds. So a map that only grows
// doubles, and one that loses as many keys as it gets stays the size it is.
static __attribute__((noinline)) void dy_map_room(dy_map *m, int64_t size, int64_t least) {
    int64_t cap = 1;
    while (cap < least || cap < m->len * 2) {
        DY_IF_NOT(cap < (1 << 30)) dy_panic("memory", "the map is too large");
        cap *= 2;
    }
    DY_IF_NOT((uint64_t)cap <= (SIZE_MAX / 2) / (uint64_t)(size + 8)) dy_panic("memory", "out of memory");
    char *q = dy_alloc(cap * (size + 8), 1);
    memset(q, 0, (size_t)cap * 8);
    dy_map now = {q + cap * 8, (uint32_t *)q, m->len, 0, cap};
    for (int64_t i = 0; i < m->used; i++) {
        uint32_t h;
        memcpy(&h, m->p + i * size, sizeof h);
        if (!h) continue;
        memcpy(now.p + now.used * size, m->p + i * size, (size_t)size);
        dy_map_link(&now, h, now.used++);
    }
    dy_free(m->ix);
    *m = now;
}

// Forgets every pair and keeps the room. What the pairs own is dropped before.
static void dy_map_reset(dy_map *m) {
    if (m->cap) memset(m->ix, 0, (size_t)m->cap * 8);
    m->len = m->used = 0;
}

static DY_COLD void dy_map_missing(const char *loc, dy_str key) {
    dy_str b = {0};
    int64_t n = key.len;
    if (n > 80) {
        n = 80;
        while (n > 0 && ((unsigned char)key.p[n] & 0xC0) == 0x80) n--; // not in the middle of a character
    }
    dy_str_put(&b, "this map has no key ", 20);
    dy_str_put(&b, key.p, n);
    if (n < key.len) dy_str_put(&b, "...", 3);
    dy_panic_str(loc, b);
}

#ifdef DY_BARE
static void dy_print_str(dy_str s) {
    dy_put(s.p, s.len);
    dy_put("\n", 1);
}
#else
static void dy_print_str(dy_str s) {
    flockfile(stdout); // lines from two threads must not mix
    if (s.len) fwrite(s.p, 1, (size_t)s.len, stdout);
    putchar('\n');
#ifdef DY_MOTORS
    fflush(stdout); // a program that is stopped as stuck right after can't do it any more
#endif
    funlockfile(stdout);
}
#endif

static void dy_show_i(dy_str *b, int64_t v) {
    char t[24];
    dy_str_put(b, t, dy_int_text(t, v < 0 ? 0 - (uint64_t)v : (uint64_t)v, v < 0));
}
static void dy_show_u(dy_str *b, uint64_t v) {
    char t[24];
    dy_str_put(b, t, dy_int_text(t, v, false));
}
static void dy_show_bool(dy_str *b, bool v) { dy_str_put(b, v ? "true" : "false", v ? 4 : 5); }

// The shortest text that reads back as the same number, worked out with whole
// numbers of up to 1280 bits (Burger and Dybvig, 1996), so that it needs
// nothing from the C library and gives the same text everywhere.
typedef struct { uint32_t w[40]; int n; } dy_big;

static void dy_big_set(dy_big *b, uint64_t v) {
    for (b->n = 0; v; v >>= 32) b->w[b->n++] = (uint32_t)v;
}
static void dy_big_mul(dy_big *b, uint32_t m) {
    uint64_t c = 0;
    for (int i = 0; i < b->n; i++) {
        c += (uint64_t)b->w[i] * m;
        b->w[i] = (uint32_t)c;
        c >>= 32;
    }
    if (c) b->w[b->n++] = (uint32_t)c;
}
static void dy_big_pow10(dy_big *b, int k) {
    for (; k >= 9; k -= 9) dy_big_mul(b, 1000000000u);
    for (; k > 0; k--) dy_big_mul(b, 10);
}
static void dy_big_shl(dy_big *b, int bits) {
    int words = bits / 32, r = bits % 32;
    if (!b->n) return;
    if (r) {
        uint32_t top = b->w[b->n - 1] >> (32 - r);
        for (int i = b->n - 1; i > 0; i--) b->w[i] = b->w[i] << r | b->w[i - 1] >> (32 - r);
        b->w[0] <<= r;
        if (top) b->w[b->n++] = top;
    }
    if (words) {
        memmove(b->w + words, b->w, (size_t)b->n * sizeof b->w[0]);
        memset(b->w, 0, (size_t)words * sizeof b->w[0]);
        b->n += words;
    }
}
static int dy_big_cmp(const dy_big *a, const dy_big *b) {
    if (a->n != b->n) return a->n < b->n ? -1 : 1;
    for (int i = a->n - 1; i >= 0; i--) {
        if (a->w[i] != b->w[i]) return a->w[i] < b->w[i] ? -1 : 1;
    }
    return 0;
}
static void dy_big_add(dy_big *a, const dy_big *b) {
    uint64_t c = 0;
    int n = a->n > b->n ? a->n : b->n;
    for (int i = 0; i < n; i++) {
        c += (uint64_t)(i < a->n ? a->w[i] : 0) + (i < b->n ? b->w[i] : 0);
        a->w[i] = (uint32_t)c;
        c >>= 32;
    }
    a->n = n;
    if (c) a->w[a->n++] = (uint32_t)c;
}
static void dy_big_sub(dy_big *a, const dy_big *b) { // a is not smaller than b
    int64_t c = 0;
    for (int i = 0; i < a->n; i++) {
        c += (int64_t)a->w[i] - (i < b->n ? b->w[i] : 0);
        a->w[i] = (uint32_t)c;
        c >>= 32;
    }
    while (a->n && !a->w[a->n - 1]) a->n--;
}

/// The digits of a number that is above zero, and the power of ten of the first one.
static int dy_digits(char *d, int *power, uint64_t f, int e, bool edge) {
    DY_LOCAL dy_big r, s, up, down, sum; // not on the stack: a small chip has little
    bool even = !(f & 1);
    int bits = 64 - __builtin_clzll(f);
    dy_big_set(&r, f);
    dy_big_set(&s, 1);
    dy_big_set(&up, 1);
    dy_big_set(&down, 1);
    // r / s is the number, and up / s and down / s are half the way to its neighbours
    dy_big_shl(&r, (e > 0 ? e : 0) + 1 + edge);
    dy_big_shl(&s, (e < 0 ? -e : 0) + 1 + edge);
    dy_big_shl(&up, (e > 0 ? e : 0) + edge);
    dy_big_shl(&down, e > 0 ? e : 0);
    int k = (int)ceil((e + bits - 1) * 0.30102999566398114 - 1e-10);
    if (k >= 0) {
        dy_big_pow10(&s, k);
    } else {
        dy_big_pow10(&r, -k);
        dy_big_pow10(&up, -k);
        dy_big_pow10(&down, -k);
    }
    sum = r;
    dy_big_add(&sum, &up);
    if (dy_big_cmp(&sum, &s) >= (even ? 0 : 1)) {
        k++;
    } else {
        dy_big_mul(&r, 10);
        dy_big_mul(&up, 10);
        dy_big_mul(&down, 10);
    }
    *power = k - 1;
    int n = 0;
    for (;;) {
        int digit = 0;
        while (dy_big_cmp(&r, &s) >= 0) {
            dy_big_sub(&r, &s);
            digit++;
        }
        sum = r;
        dy_big_add(&sum, &up);
        bool low = dy_big_cmp(&r, &down) < (even ? 1 : 0);
        bool high = dy_big_cmp(&sum, &s) >= (even ? 0 : 1);
        if (!low && !high) {
            d[n++] = (char)('0' + digit);
            dy_big_mul(&r, 10);
            dy_big_mul(&up, 10);
            dy_big_mul(&down, 10);
            continue;
        }
        if (low && high) { // both would read back: the nearer one, and the even one of two
            dy_big_shl(&r, 1);
            int c = dy_big_cmp(&r, &s);
            high = c > 0 || (c == 0 && (digit & 1));
        }
        d[n++] = (char)('0' + digit + high);
        return n;
    }
}

static int dy_float_text(char *t, size_t size, double v, bool single) {
    (void)size;
    int n = 0;
    uint64_t f;
    int e;
    bool edge;
    if (single) {
        float x = (float)v;
        uint32_t b;
        memcpy(&b, &x, sizeof b);
        if (b >> 31) t[n++] = '-';
        f = b & 0x7fffff;
        e = (int)(b >> 23 & 0xff);
        if (e == 0xff) {
            memcpy(t + (f ? 0 : n), f ? "nan" : "inf", 4);
            return f ? 3 : n + 3;
        }
        edge = !f && e > 1;
        if (e) f |= 0x800000;
        e = (e ? e : 1) - 150;
    } else {
        uint64_t b;
        memcpy(&b, &v, sizeof b);
        if (b >> 63) t[n++] = '-';
        f = b & 0xfffffffffffffull;
        e = (int)(b >> 52 & 0x7ff);
        if (e == 0x7ff) {
            memcpy(t + (f ? 0 : n), f ? "nan" : "inf", 4);
            return f ? 3 : n + 3;
        }
        edge = !f && e > 1;
        if (e) f |= 1ull << 52;
        e = (e ? e : 1) - 1075;
    }
    if (!f) {
        t[n++] = '0';
        t[n] = 0;
        return n;
    }
    char d[20];
    int power, digits = dy_digits(d, &power, f, e, edge);
    double a = fabs(single ? (double)(float)v : v);
    // as `%g` does it, but without a power of ten for the sizes that people read
    if ((power < -4 || power >= digits) && !(a >= 1e-5 && a < 1e16)) {
        t[n++] = d[0];
        if (digits > 1) t[n++] = '.';
        for (int i = 1; i < digits; i++) t[n++] = d[i];
        t[n++] = 'e';
        t[n++] = power < 0 ? '-' : '+';
        if (power < 0) power = -power;
        if (power < 10) t[n++] = '0';
        n += dy_int_text(t + n, (uint64_t)power, false);
    } else if (power >= digits) { // a whole number that is written out in full
        n += dy_int_text(t + n, (uint64_t)a, false);
    } else if (power < 0) {
        t[n++] = '0';
        t[n++] = '.';
        for (int i = -1; i > power; i--) t[n++] = '0';
        for (int i = 0; i < digits; i++) t[n++] = d[i];
    } else {
        for (int i = 0; i <= power || i < digits; i++) {
            if (i == power + 1) t[n++] = '.';
            t[n++] = i < digits ? d[i] : '0';
        }
    }
    t[n] = 0;
    return n;
}
static void dy_show_float(dy_str *b, double v, bool single) {
    char t[64];
    int k = dy_float_text(t, sizeof t, v, single);
    dy_str_put(b, t, k);
    if (isfinite(v) && !strpbrk(t, ".e")) dy_str_put(b, ".0", 2);
}
static void dy_show_qty(dy_str *b, double v, const char *unit) {
    char t[64];
    dy_str_put(b, t, dy_float_text(t, sizeof t, v, false));
    dy_str_put(b, " ", 1);
    dy_str_put(b, unit, (int64_t)strlen(unit));
}
static void dy_show_quoted(dy_str *b, dy_str s) {
    dy_str_put(b, "\"", 1);
    dy_str_put(b, s.p, s.len);
    dy_str_put(b, "\"", 1);
}

// ---- time ----

// Tests run on a clock that only moves when the program looks at it or sleeps,
// so a test that waits an hour is over at once.
#ifdef DY_HOST_CLOCK
extern double dyno_now(void);
extern void dyno_sleep(double seconds);

// The clock of the firmware has to count on. After a jump back every wait
// would be as long as the jump, so the program stops there. A step of less
// than a millisecond is the clock being unsure, and no time has passed.
static double dy_host_now(void) {
    static double last;
    static bool any;
    double t = dyno_now();
    DY_IF_NOT(isfinite(t)) {
#ifdef DY_MOTORS
        // Turning motors off can ask for the time again for their history.
        if (dy_ended) return last;
#endif
        dy_panic("dyno_now", "the clock gave no finite time");
    }
    if (any && t < last) {
        DY_IF_NOT(last - t <= 0.001) {
            last = t;
            dy_panic("dyno_now", "the clock went back, and it has to count on");
        }
        t = last;
    }
    any = true;
    return last = t;
}
#endif

static double dy_now(void) {
#ifdef DY_REPLAY
    return dy_tape_mine ? dy_tape_clock() : dy_tape_time;
#endif
    if (dy_virtual) {
        // a rate is worked out at one moment: looking at the clock in it moves nothing
        if (dy_world_busy) return dy_virtual_now;
#if defined(DY_MOTORS) && !defined(DY_HOST_CLOCK)
        DY_LOCAL double looked;
        if (dy_virtual_now < looked || dy_virtual_now >= looked + 0.005) looked = dy_virtual_now, dy_due = true;
#endif
        return dy_virtual_now += 1e-6;
    }
#ifdef DY_HOST_CLOCK
    return dy_host_now();
#elif defined(DY_RECORD)
    return dy_rec_clock();
#else
    return dy_clock();
#endif
}

// A reading is good for a while after it was taken. One from later than now
// was taken by a clock that has gone back since, and is not.
static bool dy_fresh(double at, double limit) {
    double age = dy_now() - at;
    return age >= 0 && age <= limit;
}

static void dy_wait(double d) {
    if (!(d > 0)) return;
    if (dy_virtual) {
        dy_virtual_now += d;
        return;
    }
#ifdef DY_REPLAY
    return; // the recording has the time, and nothing to wait for
#endif
#ifndef DY_BARE
    fflush(stdout);
#endif
#ifdef DY_HOST_CLOCK
    dyno_sleep(d);
#else
    dy_nap(d);
#endif
}

static void dy_sleep(double d) {
#ifdef DY_MOTORS
    // the rules of the motors hold while the program waits, too
    if (dy_motors_on()) {
        double end = dy_now() + d, left;
        while ((left = end - dy_now()) > 0) {
            dy_wait(left < 0.005 ? left : 0.005);
            dy_check();
        }
        return;
    }
#endif
    dy_wait(d);
}

// ---- what is outside the program: numbers in a text, files, the network, serial ports ----

// Is this UTF-8, as a `str` is? No bytes that stand for nothing, no long
// forms of a short character, no halves of a pair.
static bool dy_utf8(const char *s, int64_t n) {
    const unsigned char *p = (const unsigned char *)s, *end = p + n;
    while (p < end) {
        unsigned char c = *p, lo = 0x80, hi = 0xBF;
        int more;
        if (c < 0x80) {
            p++;
            continue;
        }
        if (c >= 0xC2 && c <= 0xDF) {
            more = 1;
        } else if (c >= 0xE0 && c <= 0xEF) {
            more = 2;
            if (c == 0xE0) lo = 0xA0;
            if (c == 0xED) hi = 0x9F;
        } else if (c >= 0xF0 && c <= 0xF4) {
            more = 3;
            if (c == 0xF0) lo = 0x90;
            if (c == 0xF4) hi = 0x8F;
        } else {
            return false;
        }
        if (end - p <= more || p[1] < lo || p[1] > hi) return false;
        for (int i = 2; i <= more; i++) {
            if ((p[i] & 0xC0) != 0x80) return false;
        }
        p += more + 1;
    }
    return true;
}

// A copy of some bytes, for a new list or a new text.
static void *dy_bytes(const char *p, int64_t n) {
    if (n <= 0) return NULL;
    return memcpy(dy_alloc(n, 1), p, (size_t)n);
}

// `to_float` gives the float that is nearest to what the text says, and the
// same one on every machine. `strtod` of the C library looks at the language
// of the computer, and is not exact everywhere. Here the digits become one
// whole number over another, and the two are divided bit by bit.
typedef struct { uint32_t w[124]; int n; } dy_wide;

static void dy_wide_mul(dy_wide *a, uint32_t by, uint32_t add) {
    uint64_t carry = add;
    for (int i = 0; i < a->n; i++) {
        carry += (uint64_t)a->w[i] * by;
        a->w[i] = (uint32_t)carry;
        carry >>= 32;
    }
    if (carry) a->w[a->n++] = (uint32_t)carry;
}
static int dy_wide_bits(const dy_wide *a) {
    return a->n ? a->n * 32 - __builtin_clz(a->w[a->n - 1]) : 0;
}
static void dy_wide_shl(dy_wide *a, int by) {
    int words = by / 32, bits = by % 32;
    if (!a->n) return;
    if (bits) {
        uint32_t carry = 0;
        for (int i = 0; i < a->n; i++) {
            uint32_t v = a->w[i];
            a->w[i] = (v << bits) | carry;
            carry = v >> (32 - bits);
        }
        if (carry) a->w[a->n++] = carry;
    }
    if (words) {
        memmove(a->w + words, a->w, (size_t)a->n * 4);
        memset(a->w, 0, (size_t)words * 4);
        a->n += words;
    }
}
static int dy_wide_cmp(const dy_wide *a, const dy_wide *b) {
    if (a->n != b->n) return a->n < b->n ? -1 : 1;
    for (int i = a->n - 1; i >= 0; i--) {
        if (a->w[i] != b->w[i]) return a->w[i] < b->w[i] ? -1 : 1;
    }
    return 0;
}
// a is not smaller than b
static void dy_wide_sub(dy_wide *a, const dy_wide *b) {
    uint32_t borrow = 0;
    for (int i = 0; i < a->n; i++) {
        uint64_t take = (uint64_t)(i < b->n ? b->w[i] : 0) + borrow;
        borrow = a->w[i] < take;
        a->w[i] = (uint32_t)(a->w[i] - take);
    }
    while (a->n && !a->w[a->n - 1]) a->n--;
}

static bool dy_to_float(dy_str s, double *out) {
    static const uint32_t tens[10] = {1, 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000, 1000000000};
    const unsigned char *p = (const unsigned char *)s.p, *end = p + s.len;
    bool minus = false, any = false, dot = false;
    bool more = false; // a digit that found no room was not a 0
    unsigned char digits[800];
    int n = 0;
    int64_t point = 0, e = 0; // the number is 0.DIGITS times ten to the `point`
    uint64_t bits = 0;
    if (p < end && (*p == '+' || *p == '-')) minus = *p++ == '-';
    for (; p < end; p++) {
        if (*p == '.' && !dot) {
            dot = true;
            continue;
        }
        if (*p < '0' || *p > '9') break;
        any = true;
        if (n == 0 && *p == '0') {
            if (dot) point--;
            continue;
        }
        if (n < (int)sizeof digits) digits[n++] = (unsigned char)(*p - '0');
        else if (*p != '0') more = true;
        if (!dot) point++;
    }
    if (!any) return false;
    if (p < end && (*p == 'e' || *p == 'E')) {
        bool down = false;
        p++;
        if (p < end && (*p == '+' || *p == '-')) down = *p++ == '-';
        if (p == end || *p < '0' || *p > '9') return false;
        for (; p < end && *p >= '0' && *p <= '9'; p++) {
            if (e < 1000000000000000LL) e = e * 10 + (*p - '0');
        }
        if (down) e = -e;
    }
    if (p != end) return false;
    // zeros at the end say nothing, unless digits after them were left out
    while (!more && n && !digits[n - 1]) n--;
    point += e;
    if (n && point > 310) return false; // more than a float holds
    if (n && point >= -330) {
        dy_wide num, den;
        num.n = 0;
        den.n = 1;
        den.w[0] = 1;
        for (int i = 0; i < n; i++) dy_wide_mul(&num, 10, digits[i]);
        int64_t left = point - n;
        dy_wide *scaled = left < 0 ? &den : &num;
        for (left = left < 0 ? -left : left; left > 0; left -= 9) dy_wide_mul(scaled, tens[left < 9 ? left : 9], 0);
        int ex = dy_wide_bits(&num) - dy_wide_bits(&den);
        if (ex >= 0) dy_wide_shl(&den, ex);
        else dy_wide_shl(&num, -ex);
        if (dy_wide_cmp(&num, &den) < 0) {
            dy_wide_shl(&num, 1);
            ex--;
        }
        // now the number is num / den times two to the `ex`, and num / den is 1 or more, and less than 2
        uint64_t q = 0;
        for (int i = 0; i < 64; i++) {
            q <<= 1;
            if (dy_wide_cmp(&num, &den) >= 0) {
                dy_wide_sub(&num, &den);
                q |= 1;
            }
            dy_wide_shl(&num, 1);
        }
        bool rest = more || num.n != 0;
        if (ex > 1023) return false;
        // 53 of the 64 bits stay, fewer for a number that is too small for that
        int drop = ex < -1022 ? 11 + (-1022 - ex) : 11;
        if (drop <= 64) {
            uint64_t m = drop == 64 ? 0 : q >> drop;
            uint64_t part = drop == 64 ? q : q & (((uint64_t)1 << drop) - 1), half = (uint64_t)1 << (drop - 1);
            // to the nearest one, and to the even one when it is in the middle
            if (part > half || (part == half && (rest || (m & 1)))) m++;
            if (ex < -1022) {
                bits = m;
            } else {
                if (m >> 53) {
                    m >>= 1;
                    ex++;
                }
                if (ex > 1023) return false;
                bits = ((uint64_t)(ex + 1023) << 52) | (m & (((uint64_t)1 << 52) - 1));
            }
        }
    }
    if (minus) bits |= (uint64_t)1 << 63;
    memcpy(out, &bits, sizeof bits);
    return true;
}

#ifdef DY_IO
#include <errno.h>
#ifndef _WIN32
#include <sys/stat.h>
#endif

// In a test there is no disk. A file is what the test said it holds, and what
// the program wrote to it. This is not memory of the program, so it is not
// counted with it.
typedef struct {
    char *path, *holds, *wrote;
    int64_t path_n, holds_n, wrote_n;
    bool there;
} dy_file;
static dy_file *dy_files;
static int dy_files_n;

#ifdef DY_NET
static void dy_net_reset(void);
static void dy_net_done(void);
#endif
static void dy_io_reset(void) {
#ifdef DY_NET
    dy_net_reset();
#endif
    for (int i = 0; i < dy_files_n; i++) {
        free(dy_files[i].path);
        free(dy_files[i].holds);
        free(dy_files[i].wrote);
    }
    free(dy_files);
    dy_files = NULL;
    dy_files_n = 0;
}
static void *dy_io_room(void *p, size_t n) {
    void *q = realloc(p, n ? n : 1);
    DY_IF_NOT(q) dy_panic("memory", "out of memory");
    return q;
}
static dy_file *dy_file_at(dy_str path, bool add) {
    for (int i = 0; i < dy_files_n; i++) {
        if (dy_files[i].path_n == path.len && (path.len == 0 || memcmp(dy_files[i].path, path.p, (size_t)path.len) == 0)) return &dy_files[i];
    }
    if (!add) return NULL;
    dy_files = dy_io_room(dy_files, ((size_t)dy_files_n + 1) * sizeof(dy_file));
    dy_file *f = &dy_files[dy_files_n++];
    memset(f, 0, sizeof *f);
    f->path = dy_io_room(NULL, (size_t)path.len);
    if (path.len) memcpy(f->path, path.p, (size_t)path.len);
    f->path_n = path.len;
    return f;
}
static void dy_file_put(char **to, int64_t *n, const char *p, int64_t len, bool add) {
    int64_t from = add ? *n : 0;
    *to = dy_io_room(*to, (size_t)(from + len));
    if (len > 0) memcpy(*to + from, p, (size_t)len);
    *n = from + len;
}
static void dy_file_given(dy_str path, const char *p, int64_t n) {
    dy_file *f = dy_file_at(path, true);
    dy_file_put(&f->holds, &f->holds_n, p, n, false);
    f->there = true;
}
static dy_str dy_file_written(dy_str path) {
    dy_file *f = dy_file_at(path, false);
    dy_str r = {0};
    if (f) dy_str_put(&r, f->wrote, f->wrote_n);
    return r;
}

static void dy_file_error(dy_str *out, bool reading, dy_str path, const char *why) {
    dy_str r = {0};
    dy_str_put(&r, reading ? "can't read " : "can't write ", reading ? 11 : 12);
    dy_str_put(&r, path.p, path.len);
    dy_str_put(&r, ": ", 2);
    dy_str_put(&r, why, (int64_t)strlen(why));
    *out = r;
}

// The path as the system takes it. NULL for one that names nothing: it is
// empty, has a zero byte in it or is not UTF-8.
#ifdef _WIN32
typedef wchar_t dy_path_char;
#else
typedef char dy_path_char;
#endif
static dy_path_char *dy_path(dy_str path) {
    if (path.len == 0 || memchr(path.p, 0, (size_t)path.len) || !dy_utf8(path.p, path.len)) return NULL;
#ifdef _WIN32
    int n = path.len > 32000 ? 0 : MultiByteToWideChar(CP_UTF8, 0, path.p, (int)path.len, NULL, 0);
    if (n <= 0) return NULL;
    wchar_t *z = dy_io_room(NULL, ((size_t)n + 1) * sizeof(wchar_t));
    MultiByteToWideChar(CP_UTF8, 0, path.p, (int)path.len, z, n);
#else
    int64_t n = path.len;
    char *z = dy_io_room(NULL, (size_t)n + 1);
    memcpy(z, path.p, (size_t)n);
#endif
    z[n] = 0;
    return z;
}
static bool dy_is_folder(const dy_path_char *z) {
#ifdef _WIN32
    DWORD a = GetFileAttributesW(z);
    return a != INVALID_FILE_ATTRIBUTES && (a & FILE_ATTRIBUTE_DIRECTORY);
#else
    struct stat st;
    return stat(z, &st) == 0 && S_ISDIR(st.st_mode);
#endif
}
static FILE *dy_file_open(const dy_path_char *z, const char *how) {
#ifdef _WIN32
    wchar_t w[3] = {(wchar_t)how[0], (wchar_t)how[1], 0};
    return _wfopen(z, w);
#else
    return fopen(z, how);
#endif
}
// Why it went wrong, in the same few words on every system.
static const char *dy_file_why(const dy_path_char *z, int e, bool reading) {
    if (!z) return reading ? "no such file" : "no such folder";
    if (dy_is_folder(z)) return "is a folder";
    switch (e) {
    case ENOENT:
    case ENOTDIR: return reading ? "no such file" : "no such folder";
    case EACCES:
    case EPERM:
    case EROFS: return "not allowed";
    case EISDIR: return "is a folder";
    case ENOSPC: return "the disk is full";
    }
    return reading ? "the read failed" : "the write failed";
}

#ifdef DY_RECORD
// Bytes on a recording: lines of their own after the step, short enough to read.
static void dy_rec_bytes(const char *p, int64_t n) {
    static const char hex[] = "0123456789abcdef";
    char line[840];
    for (int64_t at = 0; at < n;) {
        int k = 6;
        memcpy(line, "bytes ", 6);
        for (int i = 0; i < 200 && at < n; i++, at++) {
            unsigned char c = (unsigned char)p[at];
            if (c == '\\' || c == '\n' || c == '\r' || c == '\t') {
                line[k++] = '\\';
                line[k++] = c == '\n' ? 'n' : c == '\r' ? 'r' : c == '\t' ? 't' : '\\';
            } else if (c >= 0x20 && c < 0x7F) {
                line[k++] = (char)c;
            } else {
                line[k++] = '\\';
                line[k++] = 'x';
                line[k++] = hex[c >> 4];
                line[k++] = hex[c & 15];
            }
        }
        line[k++] = '\n';
        line[k] = 0;
        // a step that is longer than the buffer goes to the file in parts
        if (dy_rec_at + (size_t)k + 2048 > sizeof dy_rec_buf) {
            dy_rec_whole = dy_rec_at;
            dy_rec_save();
        }
        dy_rec_text(line);
    }
}
// A step with a file in it: what the program asked with, and what came back.
static void dy_rec_file(const char *name, dy_str path, const char *sent, int64_t sent_n, int tag, const char *got, int64_t got_n) {
    if (!dy_tape_mine) return;
    dy_rec_text("f ");
    dy_rec_text(name);
    dy_rec_int(path.len);
    dy_rec_int(sent_n);
    dy_rec_text(" =");
    dy_rec_int(tag);
    dy_rec_int(got_n);
    dy_rec_text("\n");
    dy_rec_bytes(path.p, path.len);
    dy_rec_bytes(sent, sent_n);
    dy_rec_bytes(got, got_n);
    dy_rec_whole = dy_rec_at;
}
#endif

#ifdef DY_REPLAY
// The bytes that follow a step of the recording.
static void dy_tape_bytes(char *to, int64_t want) {
    int64_t got = 0;
    while (got < want) {
        long from = ftell(dy_tape);
        if (!fgets(dy_tape_line, sizeof dy_tape_line, dy_tape) || strncmp(dy_tape_line, "bytes ", 6) != 0) {
            // the run was stopped in the middle of this step, or the recording is cut off there
            fseek(dy_tape, from, SEEK_SET);
            dy_tape_next();
            if (dy_tape_kind == 'S' || dy_tape_kind == 0) dy_tape_over('f', "");
            dy_tape_damaged();
        }
        for (const char *p = dy_tape_line + 6; *p && *p != '\n'; p++) {
            int c = (unsigned char)*p;
            if (c == '\\' && p[1] && strchr("\\nrt", p[1])) {
                p++;
                c = *p == 'n' ? '\n' : *p == 'r' ? '\r' : *p == 't' ? '\t' : '\\';
            } else if (c == '\\') {
                char two[3] = {p[1] == 'x' ? p[2] : 0, p[1] == 'x' && p[2] ? p[3] : 0, 0};
                char *end;
                c = (int)strtol(two, &end, 16);
                if (end != two + 2) dy_tape_damaged();
                p += 3;
            }
            if (got == want) dy_tape_damaged();
            to[got++] = (char)c;
        }
    }
}
// A short piece of some bytes for a message, around the place `at`.
static void dy_tape_piece(char *b, size_t room, const char *p, int64_t n, int64_t at) {
    size_t k = 0;
    int64_t from = n <= 40 ? 0 : at > 8 ? at - 8 : 0, to = from + 40 < n ? from + 40 : n;
    b[k++] = '"';
    if (from > 0) k += (size_t)snprintf(b + k, room - k, "...");
    for (int64_t i = from; i < to && k + 12 < room; i++) {
        unsigned char c = (unsigned char)p[i];
        if (c == '\n') k += (size_t)snprintf(b + k, room - k, "\\n");
        else if (c == '"' || c == '\\') k += (size_t)snprintf(b + k, room - k, "\\%c", c);
        else if (c >= 0x20 && c < 0x7F) b[k++] = (char)c;
        else k += (size_t)snprintf(b + k, room - k, "\\x%02x", c);
    }
    snprintf(b + k, room - k, to < n ? "...\"" : "\"");
}
// What goes out has to be what went out then.
static void dy_tape_same_bytes(const char *name, bool path, const char *then, int64_t then_n, const char *now, int64_t now_n) {
    if (then_n == now_n && (now_n == 0 || memcmp(then, now, (size_t)now_n) == 0)) return;
    int64_t at = 0;
    while (at < then_n && at < now_n && then[at] == now[at]) at++;
    char a[200], b[200], all[640];
    dy_tape_piece(a, sizeof a, then, then_n, at);
    dy_tape_piece(b, sizeof b, now, now_n, at);
    if (path) snprintf(all, sizeof all, "the recorded run asked `%s` with %s, and this program asks it with %s", name, a, b);
    else snprintf(all, sizeof all, "the recorded run gave `%s` %s, and this program gives it %s", name, a, b);
    dy_tape_report(false, all);
}
// The step of the recording that the program is at now. It gives back what
// came back then, and no file is touched.
static int dy_tape_file(const char *name, dy_str path, const char *sent, int64_t sent_n, dy_str *got) {
    dy_tape_want('f', name);
    long long path_n = dy_tape_int(), then_n = dy_tape_int();
    dy_tape_word();
    long long tag = dy_tape_int(), n = dy_tape_int();
    if (path_n < 0 || then_n < 0 || n < 0 || path_n > (1LL << 40) || then_n > (1LL << 40) || n > (1LL << 40)) dy_tape_damaged();
    char *then = dy_io_room(NULL, (size_t)(path_n + then_n));
    dy_tape_bytes(then, path_n);
    dy_tape_bytes(then + path_n, then_n);
    dy_tape_same_bytes(name, true, then, path_n, path.p, path.len);
    dy_tape_same_bytes(name, false, then + path_n, then_n, sent, sent_n);
    free(then);
    if (got && n > 0) {
        *got = (dy_str){dy_alloc(n, 1), n, n};
        dy_tape_bytes(got->p, n);
    }
    dy_tape_done();
    return (int)tag;
}
#endif

static bool dy_file_read_now(dy_str path, bool text, dy_str *out) {
    if (dy_testing) {
        dy_file *f = dy_file_at(path, false);
        if (!f || !f->there) {
            dy_file_error(out, true, path, "no such file");
            return true;
        }
        dy_str_put(out, f->holds, f->holds_n);
    } else {
        dy_path_char *z = dy_path(path);
        FILE *f = z ? dy_file_open(z, "rb") : NULL;
        dy_str r = {0};
        bool bad = !f;
        while (!bad) {
            if (r.cap - r.len < 4096) {
                dy_room g = dy_grow(r.p, r.cap, r.cap ? r.cap * 2 : 8192, 1);
                r.p = g.p;
                r.cap = g.cap;
            }
            size_t k = fread(r.p + r.len, 1, (size_t)(r.cap - r.len), f);
            r.len += (int64_t)k;
            if (k == 0) {
                bad = ferror(f) != 0;
                break;
            }
        }
        int e = errno;
        if (f) fclose(f);
        if (bad) {
            dy_str_drop(&r);
            dy_file_error(out, true, path, dy_file_why(z, e, true));
            free(z);
            return true;
        }
        free(z);
        if (r.len == 0) {
            dy_str_drop(&r);
            r = (dy_str){0};
        }
        *out = r;
    }
    if (text && !dy_utf8(out->p, out->len)) {
        dy_str_drop(out);
        dy_file_error(out, true, path, "not text");
        return true;
    }
    return false;
}
static bool dy_file_write_now(dy_str path, const char *p, int64_t n, bool add, dy_str *err) {
    if (dy_testing) {
        dy_file *f = dy_file_at(path, true);
        dy_file_put(&f->holds, &f->holds_n, p, n, add && f->there);
        dy_file_put(&f->wrote, &f->wrote_n, p, n, add);
        f->there = true;
        return false;
    }
    dy_path_char *z = dy_path(path);
    FILE *f = z ? dy_file_open(z, add ? "ab" : "wb") : NULL;
    bool bad = !f;
    if (f && n > 0 && fwrite(p, 1, (size_t)n, f) != (size_t)n) bad = true;
    int e = errno;
    if (f && fclose(f) != 0 && !bad) {
        bad = true;
        e = errno;
    }
    if (bad) dy_file_error(err, false, path, dy_file_why(z, e, false));
    free(z);
    return bad;
}
static bool dy_file_exists_now(dy_str path) {
    if (dy_testing) {
        dy_file *f = dy_file_at(path, false);
        return f && f->there;
    }
    dy_path_char *z = dy_path(path);
    bool there = false;
    if (z) {
#ifdef _WIN32
        there = GetFileAttributesW(z) != INVALID_FILE_ATTRIBUTES && !dy_is_folder(z);
#else
        struct stat st;
        there = stat(z, &st) == 0 && !S_ISDIR(st.st_mode);
#endif
    }
    free(z);
    return there;
}

// `name` is the function of the program: `read_file` or `read_bytes`.
static bool dy_file_read(dy_str path, const char *name, dy_str *out) {
#ifdef DY_REPLAY
    return dy_tape_file(name, path, NULL, 0, out) != 0;
#else
    bool bad = dy_file_read_now(path, name[5] == 'f', out);
#ifdef DY_RECORD
    dy_rec_file(name, path, NULL, 0, bad, out->p, out->len);
#endif
    return bad;
#endif
}
static bool dy_file_write(dy_str path, const char *p, int64_t n, const char *name, dy_str *err) {
#ifdef DY_REPLAY
    return dy_tape_file(name, path, p, n, err) != 0;
#else
    bool bad = dy_file_write_now(path, p, n, name[0] == 'a', err);
#ifdef DY_RECORD
    dy_rec_file(name, path, p, n, bad, err->p, err->len);
#endif
    return bad;
#endif
}
static bool dy_file_exists(dy_str path) {
#ifdef DY_REPLAY
    return dy_tape_file("file_exists", path, NULL, 0, NULL) != 0;
#else
    bool there = dy_file_exists_now(path);
#ifdef DY_RECORD
    dy_rec_file("file_exists", path, NULL, 0, there, NULL, 0);
#endif
    return there;
#endif
}

// ---- the network ----

#ifdef DY_NET
#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
typedef SOCKET dy_sock;
#define DY_NO_SOCK INVALID_SOCKET
#define DY_NET_E(x) WSA##x
static int dy_net_errno(void) { return WSAGetLastError(); }
#else
#include <arpa/inet.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <pthread.h>
#include <sys/socket.h>
#include <unistd.h>
typedef int dy_sock;
#define DY_NO_SOCK (-1)
#define DY_NET_E(x) x
#define closesocket close
static int dy_net_errno(void) { return errno; }
#endif

// What is open: a socket, or in a test and in a replay only what waits to be
// received. A handle of the program is the place in this row, counted from 1.
typedef struct { char *from, *data; int64_t from_n, n; } dy_pack;
typedef struct {
    char kind;    // 0 when the place is free. u: udp, t: tcp, l: a listener, s: a serial port
    bool made_up; // there is no socket behind it
    bool broken;  // a part of something went out and the rest did not
    dy_sock s;
    int stand;    // a test: which stand-in answers, or -1
    char *wait;   // a test: what it answered and the program has not received yet
    int64_t wait_n, wait_at;
    dy_pack *packs;
    int packs_n, packs_at;
} dy_port;
static dy_port *dy_ports;
static int dy_ports_n, dy_ports_made;

// What a test gave for an address, and what the program sent there.
typedef struct {
    char kind;
    char *addr, *sent;
    int64_t addr_n, sent_n;
    dy_fn f;
} dy_stand;
static dy_stand *dy_stands;
static int dy_stands_n;

static dy_port *dy_port_at(int64_t id) {
    return id > 0 && id <= dy_ports_n && dy_ports[id - 1].kind ? &dy_ports[id - 1] : NULL;
}
static int64_t dy_port_new(char kind, dy_sock s, bool made_up) {
    int i = 0;
    while (i < dy_ports_n && dy_ports[i].kind) i++;
    if (i == dy_ports_n) dy_ports = dy_io_room(dy_ports, ((size_t)++dy_ports_n) * sizeof(dy_port));
    memset(&dy_ports[i], 0, sizeof(dy_port));
    dy_ports[i].kind = kind;
    dy_ports[i].s = s;
    dy_ports[i].made_up = made_up;
    dy_ports[i].stand = -1;
    return i + 1;
}
static void dy_port_close(int64_t id) {
    dy_port *p = dy_port_at(id);
    if (!p) return;
    if (!p->made_up) closesocket(p->s);
    free(p->wait);
    for (int i = 0; i < p->packs_n; i++) {
        free(p->packs[i].from);
        free(p->packs[i].data);
    }
    free(p->packs);
    memset(p, 0, sizeof *p);
}

static int dy_stand_at(char kind, const char *addr, int64_t n) {
    for (int i = 0; i < dy_stands_n; i++) {
        if (dy_stands[i].kind == kind && dy_stands[i].addr_n == n && (n == 0 || memcmp(dy_stands[i].addr, addr, (size_t)n) == 0)) return i;
    }
    return -1;
}
// `given tcp("...") = fn`: the function is the test's from here on.
static void dy_net_given(char kind, dy_str addr, dy_fn f) {
    int i = dy_stand_at(kind, addr.p, addr.len);
    if (i >= 0) {
        dy_fn_drop(&dy_stands[i].f);
    } else {
        i = dy_stands_n++;
        dy_stands = dy_io_room(dy_stands, (size_t)dy_stands_n * sizeof(dy_stand));
        memset(&dy_stands[i], 0, sizeof(dy_stand));
        dy_stands[i].kind = kind;
        dy_file_put(&dy_stands[i].addr, &dy_stands[i].addr_n, addr.p, addr.len, false);
    }
    dy_stands[i].f = f;
}
// The test's own run is over: what it gave is let go of, so that it doesn't
// count as memory that the program lost.
static void dy_net_done(void) {
    for (int i = 0; i < dy_stands_n; i++) {
        dy_fn_drop(&dy_stands[i].f);
        dy_stands[i].f = (dy_fn){0};
    }
}
static void dy_net_reset(void) {
    int64_t live = dy_live;
    dy_net_done();
    dy_live = live;
    for (int i = 0; i < dy_stands_n; i++) {
        free(dy_stands[i].addr);
        free(dy_stands[i].sent);
    }
    free(dy_stands);
    dy_stands = NULL;
    dy_stands_n = 0;
    for (int i = 0; i < dy_ports_n; i++) dy_port_close(i + 1);
    free(dy_ports);
    dy_ports = NULL;
    dy_ports_n = dy_ports_made = 0;
}
static DY_COLD void dy_net_no_stand(const char *loc, const char *kind, dy_str addr) {
    char b[600];
    int n = addr.len > 120 ? 120 : (int)addr.len;
    snprintf(b, sizeof b, "this test gave `%.*s` no stand-in. Write `given %s(\"%.*s\") = fn(sent: [u8]) -> [u8] { ... }` first", n, addr.p, kind, n, addr.p);
    dy_panic(loc, b);
}
// `sent_to("...")`: everything the program sent to the address in this test.
static dy_str dy_net_sent_to(dy_str addr) {
    dy_str r = {0};
    for (int i = 0; i < dy_stands_n; i++) {
        dy_stand *s = &dy_stands[i];
        if (s->addr_n == addr.len && (addr.len == 0 || memcmp(s->addr, addr.p, (size_t)addr.len) == 0) && s->sent_n > 0) {
            char *q = dy_alloc(r.len + s->sent_n, 1);
            if (r.len) memcpy(q, r.p, (size_t)r.len);
            memcpy(q + r.len, s->sent, (size_t)s->sent_n);
            dy_free(r.p);
            r = (dy_str){q, r.len + s->sent_n, r.len + s->sent_n};
        }
    }
    return r;
}
// "192.168.1.20:502" as four numbers and a port. An address has no other form here.
static bool dy_addr_numbers(const char *p, int64_t n, int part[5]) {
    int k = 0, digits = 0;
    memset(part, 0, 5 * sizeof(int));
    for (int64_t i = 0; i < n; i++) {
        char c = p[i];
        if (c >= '0' && c <= '9') {
            if (++digits > (k == 4 ? 5 : 3) || (digits == 2 && part[k] == 0)) return false;
            part[k] = part[k] * 10 + (c - '0');
        } else if (digits && ((c == '.' && k < 3) || (c == ':' && k == 3))) {
            k++;
            digits = 0;
        } else {
            return false;
        }
    }
    return k == 4 && digits && part[0] < 256 && part[1] < 256 && part[2] < 256 && part[3] < 256 && part[4] > 0 && part[4] < 65536;
}
// A name and a port, as `tcp_connect` takes them: where the colon is, and the port.
#define DY_NO_HOST_PORT "the address has to be a host and a port, as in 192.168.1.20:502"
static bool dy_addr_named(dy_str addr, int64_t *colon, int64_t *port) {
    int64_t c = addr.len - 1, v = 0;
    while (c >= 0 && addr.p[c] != ':') c--;
    bool good = c > 0 && addr.len - c - 1 >= 1 && addr.len - c - 1 <= 5 && !memchr(addr.p, 0, (size_t)addr.len) && !memchr(addr.p, ':', (size_t)c);
    for (int64_t i = c + 1; good && i < addr.len; i++) {
        good = addr.p[i] >= '0' && addr.p[i] <= '9';
        v = v * 10 + (addr.p[i] - '0');
    }
    *colon = c;
    *port = v;
    return good && v >= 1 && v <= 65535;
}
// What no packet can be, in a test too.
static const char *dy_udp_refused(dy_str addr, int64_t n) {
    int part[5];
    if (!dy_addr_numbers(addr.p, addr.len, part)) return "the address has to be numbers and a port, as in 192.168.1.20:9000";
    return n > 65507 ? "too large" : NULL;
}
// A send in a test: the stand-in that gets it, or NULL where there is no test.
static dy_fn *dy_udp_stand(dy_str addr, const char *p, int64_t n, const char *loc) {
    if (!dy_testing || dy_udp_refused(addr, n)) return NULL;
    int i = dy_stand_at('u', addr.p, addr.len);
    if (i < 0) dy_net_no_stand(loc, "udp", addr);
    dy_file_put(&dy_stands[i].sent, &dy_stands[i].sent_n, p, n, true);
    return &dy_stands[i].f;
}
static dy_fn *dy_tcp_stand(int64_t id, const char *p, int64_t n) {
    dy_port *port = dy_port_at(id);
    if (!dy_testing || !port || port->stand < 0) return NULL;
    dy_file_put(&dy_stands[port->stand].sent, &dy_stands[port->stand].sent_n, p, n, true);
    return &dy_stands[port->stand].f;
}
// What the stand-in answered: the program receives it next.
static void dy_udp_feed(int64_t id, dy_str from, const char *p, int64_t n) {
    dy_port *port = dy_port_at(id);
    if (!port || n <= 0) return;
    port->packs = dy_io_room(port->packs, ((size_t)port->packs_n + 1) * sizeof(dy_pack));
    dy_pack *k = &port->packs[port->packs_n++];
    memset(k, 0, sizeof *k);
    dy_file_put(&k->from, &k->from_n, from.p, from.len, false);
    dy_file_put(&k->data, &k->n, p, n, false);
}
static void dy_tcp_feed(int64_t id, const char *p, int64_t n) {
    dy_port *port = dy_port_at(id);
    if (port && n > 0) dy_file_put(&port->wait, &port->wait_n, p, n, true);
}

static void dy_net_error(dy_str *out, const char *what, const char *of, int64_t of_n, const char *why) {
    dy_str r = {0};
    dy_str_put(&r, what, (int64_t)strlen(what));
    dy_str_put(&r, of, of_n);
    dy_str_put(&r, ": ", 2);
    dy_str_put(&r, why, (int64_t)strlen(why));
    *out = r;
}
// Why it went wrong, in the same few words on every system.
static const char *dy_net_why(int e) {
    if (e == DY_NET_E(ECONNREFUSED)) return "refused";
    if (e == DY_NET_E(ETIMEDOUT)) return "no answer in time";
    if (e == DY_NET_E(ENETUNREACH) || e == DY_NET_E(EHOSTUNREACH) || e == DY_NET_E(ENETDOWN)) return "no way there";
    if (e == DY_NET_E(EACCES)) return "not allowed";
    if (e == DY_NET_E(EADDRINUSE)) return "taken";
    if (e == DY_NET_E(EMSGSIZE)) return "too large";
    if (e == DY_NET_E(ECONNRESET) || e == DY_NET_E(ECONNABORTED) || e == DY_NET_E(ENOTCONN)) return "the other side closed";
#ifndef _WIN32
    if (e == EPERM) return "not allowed";
    if (e == EPIPE) return "the other side closed";
#endif
    return "failed";
}
static bool dy_net_later(int e) {
#ifdef _WIN32
    return e == WSAEWOULDBLOCK || e == WSAEINPROGRESS;
#else
    return e == EAGAIN || e == EWOULDBLOCK || e == EINPROGRESS || e == EINTR;
#endif
}

#ifndef DY_REPLAY
static void dy_net_start(void) {
#ifdef _WIN32
    static bool done;
    WSADATA w;
    if (!done) WSAStartup(MAKEWORD(2, 2), &w);
    done = true;
#endif
}
// A socket never makes the program wait by itself, and what is sent goes out at once.
static void dy_sock_tune(dy_sock s, bool tcp) {
    int one = 1;
#ifdef _WIN32
    u_long on = 1;
    ioctlsocket(s, FIONBIO, &on);
#else
    fcntl(s, F_SETFL, fcntl(s, F_GETFL, 0) | O_NONBLOCK);
    fcntl(s, F_SETFD, FD_CLOEXEC);
#endif
#ifdef SO_NOSIGPIPE
    setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, (const char *)&one, sizeof one);
#endif
    if (tcp) setsockopt(s, IPPROTO_TCP, TCP_NODELAY, (const char *)&one, sizeof one);
}
// Waits until the socket has something, or can take something, for `nap` at most.
static bool dy_sock_ready(dy_sock s, bool out, double nap) {
    if (nap > 3600) nap = 3600;
#ifdef _WIN32
    fd_set set, bad;
    FD_ZERO(&set);
    FD_SET(s, &set);
    bad = set;
    struct timeval tv = {(long)nap, (long)((nap - (double)(long)nap) * 1e6)};
    return select(0, out ? NULL : &set, out ? &set : NULL, &bad, &tv) > 0;
#else
    struct pollfd f = {s, out ? POLLOUT : POLLIN, 0};
    return poll(&f, 1, (int)ceil(nap * 1e3)) > 0;
#endif
}
#endif

// One round of a wait: the clock, the rules of the motors, and how long the
// system may wait now. `last` says that the time is up after this one.
static double dy_net_round(double end, bool *last) {
    double left = end - dy_now();
    bool on = false;
#ifdef DY_MOTORS
    on = dy_motors_on();
    if (on) dy_check();
#endif
    *last = !(left > 0);
#ifndef DY_REPLAY
    if (!*last) fflush(stdout); // what was printed shows before the wait, as before a `sleep`
#endif
#ifdef DY_HOST_CLOCK
    // the time is the host's own: it waits a millisecond of it here, and the system is only looked at
    if (!*last) dy_wait(left < 0.001 ? left : 0.001);
    return 0;
#else
    return *last ? 0 : on && left > 0.005 ? 0.005 : left;
#endif
}

#ifndef DY_REPLAY
static struct sockaddr_in dy_addr_of(const int part[5]) {
    struct sockaddr_in a;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons((unsigned short)part[4]);
    a.sin_addr.s_addr = htonl(((uint32_t)part[0] << 24) | ((uint32_t)part[1] << 16) | ((uint32_t)part[2] << 8) | (uint32_t)part[3]);
    return a;
}

// A name is looked up on a thread of its own, as the system gives no way to
// stop waiting for it. When the time is up nobody waits for that thread any
// more, and it cleans up after itself.
typedef struct {
    char *host;
    struct in_addr at;
    bool bad;
    volatile int state; // 0: at work, 1: done, 2: nobody waits
} dy_lookup;
static void dy_lookup_work(dy_lookup *l) {
    struct addrinfo hints, *res = NULL;
    memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_INET;
    hints.ai_socktype = SOCK_STREAM;
    l->bad = getaddrinfo(l->host, NULL, &hints, &res) != 0 || !res;
    if (!l->bad) l->at = ((struct sockaddr_in *)res->ai_addr)->sin_addr;
    if (res) freeaddrinfo(res);
    if (!__sync_bool_compare_and_swap(&l->state, 0, 1)) {
        free(l->host);
        free(l);
    }
}
#ifdef _WIN32
static DWORD WINAPI dy_lookup_run(LPVOID l) {
    dy_lookup_work(l);
    return 0;
}
#else
static void *dy_lookup_run(void *l) {
    dy_lookup_work(l);
    return NULL;
}
#endif
// NULL when it worked, or why not.
static const char *dy_lookup_now(const char *host, int64_t n, double end, struct in_addr *at) {
    dy_lookup *l = dy_io_room(NULL, sizeof(dy_lookup));
    memset(l, 0, sizeof *l);
    l->host = dy_io_room(NULL, (size_t)n + 1);
    memcpy(l->host, host, (size_t)n);
    l->host[n] = 0;
    bool started;
#ifdef _WIN32
    HANDLE t = CreateThread(NULL, 0, dy_lookup_run, l, 0, NULL);
    started = t != NULL;
    if (t) CloseHandle(t);
#else
    // the signals of the program stay with the thread of the program
    sigset_t all, old;
    pthread_t t;
    sigfillset(&all);
    pthread_sigmask(SIG_BLOCK, &all, &old);
    started = pthread_create(&t, NULL, dy_lookup_run, l) == 0;
    if (started) pthread_detach(t);
    pthread_sigmask(SIG_SETMASK, &old, NULL);
#endif
    if (!started) {
        bool last;
        dy_net_round(end, &last);
        free(l->host);
        free(l);
        return "failed";
    }
    for (;;) {
        bool last;
        double nap = dy_net_round(end, &last);
        if (l->state != 1 && !last) {
            dy_nap(nap < 0.002 ? nap : 0.002);
            continue;
        }
        if (l->state != 1 && __sync_bool_compare_and_swap(&l->state, 0, 2)) return "no answer in time";
        bool bad = l->bad;
        *at = l->at;
        free(l->host);
        free(l);
        return bad ? "no such host" : NULL;
    }
}

static const char *dy_bind_now(bool udp, int64_t port, int64_t *id, int64_t *got) {
    if (port < 0 || port > 65535) return "not a port";
    dy_net_start();
    dy_sock s = socket(AF_INET, udp ? SOCK_DGRAM : SOCK_STREAM, 0);
    if (s == DY_NO_SOCK) return dy_net_why(dy_net_errno());
#ifndef _WIN32
    // a server that is started again gets its port back at once
    int one = 1;
    if (!udp) setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
#endif
    struct sockaddr_in a;
    memset(&a, 0, sizeof a);
    a.sin_family = AF_INET;
    a.sin_port = htons((unsigned short)port);
#if defined(__APPLE__) || defined(_WIN32)
    // macOS and Windows give out a port that another program has at 127.0.0.1, and
    // that one gets every caller from this computer. Asking for the same place says so.
    if (!udp && port) {
        dy_sock there = socket(AF_INET, SOCK_STREAM, 0);
        a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        if (there != DY_NO_SOCK) {
#ifndef _WIN32
            setsockopt(there, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
#endif
            bool taken = bind(there, (struct sockaddr *)&a, sizeof a) != 0 && dy_net_errno() == DY_NET_E(EADDRINUSE);
            closesocket(there);
            if (taken) {
                closesocket(s);
                return dy_net_why(DY_NET_E(EADDRINUSE));
            }
        }
    }
#endif
    a.sin_addr.s_addr = htonl(INADDR_ANY);
    socklen_t an = sizeof a;
    if (bind(s, (struct sockaddr *)&a, sizeof a) != 0 || (!udp && listen(s, 16) != 0) || getsockname(s, (struct sockaddr *)&a, &an) != 0) {
        const char *why = dy_net_why(dy_net_errno());
        closesocket(s);
        return why;
    }
    dy_sock_tune(s, false);
    *got = ntohs(a.sin_port);
    *id = dy_port_new(udp ? 'u' : 'l', s, false);
    return NULL;
}

static const char *dy_udp_send_now(dy_port *port, dy_str addr, const char *p, int64_t n) {
    int part[5];
    const char *no = dy_udp_refused(addr, n);
    if (no) return no;
    dy_addr_numbers(addr.p, addr.len, part);
    struct sockaddr_in a = dy_addr_of(part);
    long k = (long)sendto(port->s, p ? p : "", (size_t)n, 0, (struct sockaddr *)&a, sizeof a);
    if (k == n) return NULL;
    int e = dy_net_errno();
    return dy_net_later(e) ? "the system is not taking it now" : dy_net_why(e);
}

static bool dy_udp_receive_now(int64_t id, double d, dy_str *from, dy_str *data) {
    static char buf[65536];
    double end = dy_now() + d;
    for (;;) {
        bool last;
        double nap = dy_net_round(end, &last);
        dy_port *port = dy_port_at(id);
        if (port && dy_sock_ready(port->s, false, nap)) {
            struct sockaddr_in a;
            socklen_t an = sizeof a;
            memset(&a, 0, sizeof a);
            long k = (long)recvfrom(port->s, buf, sizeof buf, 0, (struct sockaddr *)&a, &an);
            if (k >= 0) {
                char who[32];
                uint32_t h = ntohl(a.sin_addr.s_addr);
                int w = snprintf(who, sizeof who, "%u.%u.%u.%u:%u", h >> 24, (h >> 16) & 255, (h >> 8) & 255, h & 255, (unsigned)ntohs(a.sin_port));
                dy_str_put(from, who, w);
                *data = (dy_str){dy_bytes(buf, k), k, k};
                return true;
            }
            // Windows hands over here that something sent earlier came back
            if (!last) dy_nap(0.001);
        }
        if (last) return false;
    }
}

static const char *dy_tcp_connect_now(dy_str addr, double d, int64_t *id) {
    double end = dy_now() + d;
    int part[5];
    struct sockaddr_in a;
    dy_net_start();
    if (dy_addr_numbers(addr.p, addr.len, part)) {
        a = dy_addr_of(part);
    } else {
        int64_t colon, port;
        if (!dy_addr_named(addr, &colon, &port)) {
            bool last;
            dy_net_round(end, &last);
            return DY_NO_HOST_PORT;
        }
        memset(&a, 0, sizeof a);
        a.sin_family = AF_INET;
        a.sin_port = htons((unsigned short)port);
        const char *why = dy_lookup_now(addr.p, colon, end, &a.sin_addr);
        if (why) return why;
    }
    dy_sock s = socket(AF_INET, SOCK_STREAM, 0);
    const char *why = NULL;
    if (s == DY_NO_SOCK) why = dy_net_why(dy_net_errno());
    else dy_sock_tune(s, true);
    bool begun = false, there = false;
    for (;;) {
        bool last;
        double nap = dy_net_round(end, &last);
        if (why) return why;
        if (!begun) {
            begun = true;
            if (connect(s, (struct sockaddr *)&a, sizeof a) == 0) there = true;
            else if (!dy_net_later(dy_net_errno())) why = dy_net_why(dy_net_errno());
        }
        if (!there && !why && dy_sock_ready(s, true, nap)) {
            int e = 0;
            socklen_t en = sizeof e;
            if (getsockopt(s, SOL_SOCKET, SO_ERROR, (char *)&e, &en) != 0) e = dy_net_errno();
            if (e == 0) there = true;
            else why = dy_net_why(e);
        }
        if (there) {
            *id = dy_port_new('t', s, false);
            return NULL;
        }
        if (!why && last) why = "no answer in time";
        if (why) {
            closesocket(s);
            return why;
        }
    }
}

#if defined(DY_SERIAL) && !defined(_WIN32)
// A serial port is a row of bytes in and out, like a connection, so it sends
// and receives through the functions of one. Opening it and `clear` are its own.
#include <sys/file.h>
#include <sys/select.h>
#include <termios.h>

static bool dy_serial_rate(int64_t speed, speed_t *rate) {
#ifdef __linux__
    static const struct { int64_t speed; speed_t rate; } all[] = {
        {300, B300}, {600, B600}, {1200, B1200}, {2400, B2400}, {4800, B4800}, {9600, B9600}, {19200, B19200}, {38400, B38400},
        {57600, B57600}, {115200, B115200}, {230400, B230400}, {460800, B460800}, {500000, B500000}, {576000, B576000},
        {921600, B921600}, {1000000, B1000000}, {1152000, B1152000}, {1500000, B1500000}, {2000000, B2000000},
        {2500000, B2500000}, {3000000, B3000000}, {3500000, B3500000}, {4000000, B4000000},
    };
    for (size_t i = 0; i < sizeof all / sizeof all[0]; i++) {
        if (all[i].speed == speed) {
            *rate = all[i].rate;
            return true;
        }
    }
    return false;
#else
    *rate = (speed_t)speed; // the number is its own name there, and the driver says if it has it
    return true;
#endif
}

// 8 bits, no parity, one stop bit, no flow control, and every byte as it is.
static const char *dy_serial_open_now(dy_str path, int64_t speed, int64_t *id) {
    speed_t rate;
    if (!dy_serial_rate(speed, &rate)) return "no such speed";
    if (path.len == 0 || memchr(path.p, 0, (size_t)path.len)) return "no such port";
    char *name = dy_io_room(NULL, (size_t)path.len + 1);
    memcpy(name, path.p, (size_t)path.len);
    name[path.len] = 0;
    int fd = open(name, O_RDWR | O_NOCTTY | O_NONBLOCK | O_CLOEXEC);
    int e = errno;
    free(name);
    if (fd < 0) return e == ENOENT || e == ENOTDIR || e == ENXIO || e == ENODEV ? "no such port" : e == EACCES || e == EPERM ? "not allowed" : e == EBUSY ? "in use" : "failed";
    struct termios t;
    const char *why = NULL;
    if (!isatty(fd) || tcgetattr(fd, &t) != 0) {
        why = "not a serial port";
    } else if (flock(fd, LOCK_EX | LOCK_NB) != 0) {
        why = "in use"; // by another program that asked for it this way
    } else {
        t.c_iflag &= ~(tcflag_t)(IGNBRK | BRKINT | PARMRK | INPCK | ISTRIP | INLCR | IGNCR | ICRNL | IXON | IXOFF | IXANY);
        t.c_oflag &= ~(tcflag_t)OPOST;
        t.c_lflag &= ~(tcflag_t)(ECHO | ECHOE | ECHOK | ECHONL | ICANON | ISIG | IEXTEN);
        t.c_cflag &= ~(tcflag_t)(CSIZE | PARENB | CSTOPB);
#ifdef CRTSCTS
        t.c_cflag &= ~(tcflag_t)CRTSCTS;
#endif
        t.c_cflag |= CS8 | CREAD | CLOCAL;
        t.c_cc[VMIN] = 1; // with nothing there a read says so, and gives no empty answer
        t.c_cc[VTIME] = 0;
        cfsetispeed(&t, rate);
        cfsetospeed(&t, rate);
        if (tcsetattr(fd, TCSANOW, &t) != 0) why = errno == EINVAL ? "no such speed" : "failed";
    }
    if (why) {
        close(fd);
        return why;
    }
    *id = dy_port_new('s', fd, false);
    return NULL;
}

// Hands the bytes to the system, which sends them at the speed of the port.
static const char *dy_serial_send_now(dy_port *port, const char *p, int64_t n) {
    int64_t done = 0;
    while (done < n) {
        long k = (long)write(port->s, p + done, (size_t)(n - done));
        if (k > 0) done += k;
        else if (k < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) return "the port is full";
        else if (k == 0 || errno != EINTR) return "the port is gone";
    }
    return NULL;
}

// `select`, as `poll` is not there for every device on macOS.
static void dy_serial_ready(int fd, double nap) {
    if (nap > 3600) nap = 3600;
    if (fd >= FD_SETSIZE) {
        dy_nap(nap < 0.001 ? nap : 0.001);
        return;
    }
    fd_set set;
    FD_ZERO(&set);
    FD_SET(fd, &set);
    struct timeval tv = {(time_t)nap, (suseconds_t)((nap - (double)(long)nap) * 1e6)};
    select(fd + 1, &set, NULL, NULL, &tv);
}

static const char *dy_serial_receive_now(int64_t id, int64_t max, double d, dy_str *out) {
    double end = dy_now() + d;
    if (max > 65536) max = 65536;
    for (;;) {
        bool last;
        double nap = dy_net_round(end, &last);
        dy_port *port = dy_port_at(id);
        if (!port) return "closed";
        if (max < 1) return NULL;
        dy_serial_ready(port->s, nap);
        char *b = dy_alloc(max, 1);
        long k = (long)read(port->s, b, (size_t)max);
        if (k > 0) {
            *out = (dy_str){b, k, max};
            return NULL;
        }
        int e = errno;
        dy_free(b);
        if (k == 0 || (e != EAGAIN && e != EWOULDBLOCK && e != EINTR)) return "the port is gone";
        if (last) return NULL;
    }
}

// What has come and was not received yet is dropped.
static void dy_serial_clear_now(dy_port *port) {
    char b[4096];
    tcflush(port->s, TCIFLUSH);
    for (int i = 0; i < 256 && read(port->s, b, sizeof b) > 0; i++) {}
}
#define DY_SERIAL_NOW
#endif

static const char *dy_tcp_send_now(dy_port *port, const char *p, int64_t n) {
#ifdef DY_SERIAL_NOW
    if (port->kind == 's') return dy_serial_send_now(port, p, n);
#endif
    if (port->broken) return "closed";
    int64_t done = 0;
    while (done < n) {
        int64_t part = n - done < (1 << 20) ? n - done : (1 << 20);
#ifdef MSG_NOSIGNAL
        long k = (long)send(port->s, p + done, (size_t)part, MSG_NOSIGNAL);
#else
        long k = (long)send(port->s, p + done, (int)part, 0);
#endif
        if (k > 0) {
            done += k;
            continue;
        }
        int e = dy_net_errno();
#ifndef _WIN32
        if (e == EINTR) continue;
#endif
        // the rest of this one can't follow later, so nothing can
        if (done > 0 || !dy_net_later(e)) port->broken = true;
        return dy_net_later(e) ? "the other side is not reading" : dy_net_why(e);
    }
    return NULL;
}

static const char *dy_tcp_receive_now(int64_t id, int64_t max, double d, dy_str *out) {
#ifdef DY_SERIAL_NOW
    if (dy_port_at(id) && dy_port_at(id)->kind == 's') return dy_serial_receive_now(id, max, d, out);
#endif
    double end = dy_now() + d;
    if (max > 65536) max = 65536;
    for (;;) {
        bool last;
        double nap = dy_net_round(end, &last);
        dy_port *port = dy_port_at(id);
        if (!port || port->broken) return "closed";
        if (max < 1) return NULL;
        if (dy_sock_ready(port->s, false, nap)) {
            char *b = dy_alloc(max, 1);
            long k = (long)recv(port->s, b, (size_t)max, 0);
            if (k > 0) {
                *out = (dy_str){b, k, max};
                return NULL;
            }
            int e = dy_net_errno();
            dy_free(b);
            if (k == 0) return "the other side closed";
            if (!dy_net_later(e)) return dy_net_why(e);
        }
        if (last) return NULL;
    }
}

static bool dy_accept_now(int64_t id, double d, int64_t *conn) {
    double end = dy_now() + d;
    for (;;) {
        bool last;
        double nap = dy_net_round(end, &last);
        dy_port *port = dy_port_at(id);
        if (port && dy_sock_ready(port->s, false, nap)) {
            dy_sock s = accept(port->s, NULL, NULL);
            if (s != DY_NO_SOCK) {
                dy_sock_tune(s, true);
                *conn = dy_port_new('t', s, false);
                return true;
            }
            if (!last) dy_nap(0.001);
        }
        if (last) return false;
    }
}
#endif

#ifdef DY_REPLAY
// The wait of the recorded run: the clock and the rules, as often as then.
static void dy_net_waited(const char *name, double d) {
    if (dy_tape_kind != 't') dy_tape_want('f', name); // the message names the call, not its look at the clock
    double end = dy_now() + d;
    for (;;) {
        bool last;
        dy_net_round(end, &last);
        if (last || (dy_tape_kind == 'f' && strcmp(dy_tape_name, name) == 0)) return;
    }
}
#endif
// A step of the network on the recording: what the program asked with, what it
// sent, and what came back. `bad` is the tag, and a replay gets all of it from there.
static bool dy_net_step(const char *name, dy_str asked, const char *sent, int64_t sent_n, bool bad, dy_str *got) {
#ifdef DY_REPLAY
    (void)bad;
    return dy_tape_file(name, asked, sent, sent_n, got) != 0;
#else
#ifdef DY_RECORD
    dy_rec_file(name, asked, sent, sent_n, bad, got ? got->p : NULL, got ? got->len : 0);
#endif
    return bad;
#endif
}
static dy_str dy_net_number(char b[24], int64_t v) {
    return (dy_str){b, snprintf(b, 24, "%lld", (long long)v), 0};
}

// `udp_open` and `tcp_listen`. In a test every port is free, and port 0 gets a made-up one.
static bool dy_net_open(bool udp, int64_t port, int64_t *id, int64_t *got, dy_str *err) {
    const char *name = udp ? "udp_open" : "tcp_listen", *what = udp ? "can't open port " : "can't listen on port ", *why = NULL;
    char b[24], g[24];
    dy_str asked = dy_net_number(b, port), back = {0};
    if (dy_testing) {
        if (port < 0 || port > 65535) why = "not a port";
        else *got = port ? port : 49152 + dy_ports_made++;
    } else {
#ifndef DY_REPLAY
        why = dy_bind_now(udp, port, id, got);
#endif
    }
#ifndef DY_REPLAY
    if (why) dy_net_error(&back, what, asked.p, asked.len, why);
    else if (!dy_testing) back = dy_net_number(g, *got);
#endif
    if (!dy_testing && dy_net_step(name, asked, NULL, 0, why != NULL, &back)) {
        *err = back;
        return true;
    }
#ifdef DY_REPLAY
    *got = 0;
    for (int64_t i = 0; i < back.len; i++) *got = *got * 10 + (back.p[i] - '0');
    dy_str_drop(&back);
    *id = dy_port_new(udp ? 'u' : 'l', DY_NO_SOCK, true);
#endif
    if (dy_testing) {
        if (why) {
            *err = back;
            return true;
        }
        *id = dy_port_new(udp ? 'u' : 'l', DY_NO_SOCK, true);
    }
    return false;
}

// Outside of a test. In one the stand-in of the address got it already, unless
// no packet can be like this one.
static bool dy_udp_send(int64_t id, dy_str addr, const char *p, int64_t n, dy_str *err) {
    const char *why = NULL;
    dy_str back = {0};
#ifndef DY_REPLAY
    dy_port *port = dy_port_at(id);
    why = port ? dy_udp_send_now(port, addr, p, n) : "closed";
    if (why) dy_net_error(&back, "can't send to ", addr.p, addr.len, why);
#endif
    if (!dy_net_step("send", addr, p, n, why != NULL, &back)) return false;
    *err = back;
    return true;
}

// True with a packet. In a test that is what a stand-in answered.
static bool dy_udp_receive(int64_t id, double d, dy_str *from, dy_str *data) {
    if (dy_testing) {
        dy_port *port = dy_port_at(id);
        if (!port || port->packs_at == port->packs_n) {
            dy_sleep(d);
            return false;
        }
        dy_pack *k = &port->packs[port->packs_at++];
        dy_str_put(from, k->from, k->from_n);
        *data = (dy_str){dy_bytes(k->data, k->n), k->n, k->n};
        return true;
    }
    dy_str both = {0};
    bool none;
#ifdef DY_REPLAY
    dy_net_waited("receive", d);
    none = dy_net_step("receive", (dy_str){0}, NULL, 0, false, &both);
    int64_t cut = 0;
    while (cut < both.len && both.p[cut] != '\n') cut++;
    if (!none) {
        dy_str_put(from, both.p, cut);
        int64_t n = both.len - cut - 1;
        *data = (dy_str){dy_bytes(both.p + cut + 1, n), n > 0 ? n : 0, n > 0 ? n : 0};
    }
    dy_str_drop(&both);
#else
    none = !dy_udp_receive_now(id, d, from, data);
#ifdef DY_RECORD
    if (!none) {
        dy_str_put(&both, from->p, from->len);
        dy_str_put(&both, "\n", 1);
        dy_str_put(&both, data->p, data->len);
    }
    dy_net_step("receive", (dy_str){0}, NULL, 0, none, &both);
    dy_str_drop(&both);
#endif
#endif
    return !none;
}

// In a test the address has to have a stand-in, and the connection is there at once.
static bool dy_tcp_connect(dy_str addr, double d, const char *loc, int64_t *id, dy_str *err) {
    if (dy_testing) {
        int part[5];
        int64_t colon, port;
        if (!dy_addr_numbers(addr.p, addr.len, part) && !dy_addr_named(addr, &colon, &port)) {
            dy_net_error(err, "can't connect to ", addr.p, addr.len, DY_NO_HOST_PORT);
            return true;
        }
        int i = dy_stand_at('t', addr.p, addr.len);
        if (i < 0) dy_net_no_stand(loc, "tcp", addr);
        *id = dy_port_new('t', DY_NO_SOCK, true);
        dy_port_at(*id)->stand = i;
        return false;
    }
    const char *why = NULL;
    dy_str back = {0};
#ifdef DY_REPLAY
    dy_net_waited("tcp_connect", d);
#else
    why = dy_tcp_connect_now(addr, d, id);
    if (why) dy_net_error(&back, "can't connect to ", addr.p, addr.len, why);
#endif
    if (dy_net_step("tcp_connect", addr, NULL, 0, why != NULL, &back)) {
        *err = back;
        return true;
    }
#ifdef DY_REPLAY
    *id = dy_port_new('t', DY_NO_SOCK, true);
#endif
    return false;
}

static bool dy_tcp_send(int64_t id, const char *p, int64_t n, dy_str *err) {
    const char *why = NULL;
    dy_str back = {0};
#ifndef DY_REPLAY
    dy_port *port = dy_port_at(id);
    why = !port ? "closed" : port->made_up ? NULL : dy_tcp_send_now(port, p, n);
    if (why) dy_net_error(&back, "can't send", "", 0, why);
#endif
    if (dy_testing) {
        *err = back;
        return why != NULL;
    }
    if (!dy_net_step("send", (dy_str){0}, p, n, why != NULL, &back)) return false;
    *err = back;
    return true;
}

// True for an error, and `out` is its text. Else `out` is what came, which is
// nothing when the time was up.
static bool dy_tcp_receive(int64_t id, int64_t max, double d, dy_str *out) {
    if (dy_testing) {
        dy_port *port = dy_port_at(id);
        int64_t n = port ? port->wait_n - port->wait_at : 0;
        if (n > max) n = max;
        if (n <= 0) {
            if (max > 0) dy_sleep(d);
            return false;
        }
        *out = (dy_str){dy_bytes(port->wait + port->wait_at, n), n, n};
        port->wait_at += n;
        return false;
    }
    const char *why = NULL;
    char b[24];
    dy_str back = {0};
#ifdef DY_REPLAY
    dy_net_waited("receive", d);
#else
    why = dy_tcp_receive_now(id, max, d, &back);
    if (why) dy_net_error(&back, "can't receive", "", 0, why);
#endif
    bool bad = dy_net_step("receive", dy_net_number(b, max), NULL, 0, why != NULL, &back);
    *out = back;
    return bad;
}

static bool dy_tcp_accept(int64_t id, double d, int64_t *conn) {
    if (dy_testing) {
        dy_sleep(d); // nobody calls in a test
        return false;
    }
    bool none;
#ifdef DY_REPLAY
    dy_net_waited("accept", d);
    none = dy_net_step("accept", (dy_str){0}, NULL, 0, false, NULL);
    if (!none) *conn = dy_port_new('t', DY_NO_SOCK, true);
#else
    none = !dy_accept_now(id, d, conn);
    dy_net_step("accept", (dy_str){0}, NULL, 0, none, NULL);
#endif
    return !none;
}

#ifdef DY_SERIAL
#if defined(_WIN32) && defined(DY_SERIAL_REAL) && !defined(DY_REPLAY)
#error "a program that opens a serial port doesn't build for Windows yet"
#endif
// The speeds that a port can be asked for, on every system and in a test.
static bool dy_serial_speed(int64_t v) {
    static const int32_t all[] = {300, 600, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 500000, 576000, 921600, 1000000, 1152000, 1500000, 2000000, 2500000, 3000000, 3500000, 4000000};
    for (size_t i = 0; i < sizeof all / sizeof all[0]; i++) {
        if (all[i] == v) return true;
    }
    return false;
}

// True for an error. In a test the stand-in of the path is the port.
static bool dy_serial_open(dy_str path, int64_t speed, const char *loc, int64_t *id, dy_str *err) {
    const char *why = dy_serial_speed(speed) ? NULL : "no such speed";
    char b[24];
    dy_str back = {0}, at = dy_net_number(b, speed);
    if (dy_testing) {
        if (why) {
            dy_net_error(err, "can't open ", path.p, path.len, why);
            return true;
        }
        int i = dy_stand_at('s', path.p, path.len);
        if (i < 0) dy_net_no_stand(loc, "serial", path);
        *id = dy_port_new('s', DY_NO_SOCK, true);
        dy_port_at(*id)->stand = i;
        return false;
    }
#ifdef DY_SERIAL_NOW
    if (!why) why = dy_serial_open_now(path, speed, id);
#elif !defined(DY_REPLAY)
    if (!why) why = "no serial ports on this system yet";
#endif
#ifndef DY_REPLAY
    if (why) dy_net_error(&back, "can't open ", path.p, path.len, why);
#endif
    if (dy_net_step("serial_open", path, at.p, at.len, why != NULL, &back)) {
        *err = back;
        return true;
    }
#ifdef DY_REPLAY
    *id = dy_port_new('s', DY_NO_SOCK, true);
#endif
    return false;
}

static void dy_serial_clear(int64_t id) {
    dy_port *port = dy_port_at(id);
    if (dy_testing) {
        if (port) port->wait_at = port->wait_n;
        return;
    }
#ifdef DY_SERIAL_NOW
    if (port) dy_serial_clear_now(port);
#endif
    (void)port;
    dy_net_step("clear", (dy_str){0}, NULL, 0, false, NULL);
}
#endif
#endif
#endif

// ---- parallel loops ----

#ifdef DY_PARALLEL
typedef void (*dy_body)(void *, int64_t, int64_t);

static struct {
    pthread_mutex_t lock;
    pthread_cond_t wake, done;
    int threads, busy;
    uint64_t round;
    dy_body f;
    void *c;
    int64_t n, step, live;
    double now;
    _Atomic int64_t next;
} dy_pool = {.lock = PTHREAD_MUTEX_INITIALIZER, .wake = PTHREAD_COND_INITIALIZER, .done = PTHREAD_COND_INITIALIZER};
DY_LOCAL bool dy_inside;

// Takes pieces of the loop until none are left. A panic ends up here, and the
// thread that started the loop passes it on.
static void dy_share(void) {
    jmp_buf here;
    dy_catch = &here;
    if (setjmp(here) == 0) {
        while (!dy_failed) {
            int64_t i = atomic_fetch_add(&dy_pool.next, dy_pool.step);
            if (i >= dy_pool.n) break;
            dy_pool.f(dy_pool.c, i, dy_pool.n - i < dy_pool.step ? dy_pool.n : i + dy_pool.step);
        }
    } else if (dy_arenas) {
        dy_arenas = 1;
        dy_arena_out((dy_mark){0});
    }
    dy_catch = NULL;
}

static void *dy_worker(void *arg) {
    uint64_t round = 0;
    dy_inside = true;
#if defined(DY_MOTORS) && !defined(DY_HOST_CLOCK)
    dy_helper = true;
#endif
    pthread_mutex_lock(&dy_pool.lock);
    for (;;) {
        while (round == dy_pool.round) pthread_cond_wait(&dy_pool.wake, &dy_pool.lock);
        round = dy_pool.round;
        dy_virtual_now = dy_pool.now;
        pthread_mutex_unlock(&dy_pool.lock);
        dy_share();
        pthread_mutex_lock(&dy_pool.lock);
        dy_pool.live += dy_live;
        dy_live = 0;
        if (dy_virtual_now > dy_pool.now) dy_pool.now = dy_virtual_now;
        if (--dy_pool.busy == 0) pthread_cond_signal(&dy_pool.done);
    }
    return arg;
}

static void dy_start_workers(void) {
    const char *e = getenv("DYNO_THREADS");
#ifdef _WIN32
    long n = pthread_num_processors_np();
#elif defined(__linux__)
    // a container may use only some of the cores
    cpu_set_t may;
    long n = sched_getaffinity(0, sizeof may, &may) == 0 ? CPU_COUNT(&may) : sysconf(_SC_NPROCESSORS_ONLN);
#else
    long n = sysconf(_SC_NPROCESSORS_ONLN);
#endif
#ifdef DY_MOTORS
    if (n > 2) n--; // room for the watcher
#endif
    if (e) n = atol(e);
    if (n > 256) n = 256;
    dy_pool.threads = 1;
    pthread_attr_t a;
    pthread_attr_init(&a);
    pthread_attr_setstacksize(&a, 8 << 20);
    pthread_attr_setdetachstate(&a, PTHREAD_CREATE_DETACHED);
    pthread_t t;
    while (dy_pool.threads < n && pthread_create(&t, &a, dy_worker, NULL) == 0) dy_pool.threads++;
    pthread_attr_destroy(&a);
}

static void dy_parallel(dy_body f, void *c, int64_t n) {
    if (n <= 0) return;
    // memory from an arena belongs to one thread
    if (n == 1 || dy_inside || dy_arenas) {
        f(c, 0, n);
        return;
    }
    if (!dy_pool.threads) dy_start_workers();
    if (dy_pool.threads == 1) {
        f(c, 0, n);
        return;
    }
    pthread_mutex_lock(&dy_pool.lock);
    dy_failed = false;
    dy_pool.f = f;
    dy_pool.c = c;
    dy_pool.n = n;
    dy_pool.step = n / (dy_pool.threads * 8) + 1;
    dy_pool.next = 0;
    dy_pool.now = dy_virtual_now;
    dy_pool.busy = dy_pool.threads - 1;
    dy_pool.round++;
    pthread_cond_broadcast(&dy_pool.wake);
    pthread_mutex_unlock(&dy_pool.lock);
    dy_inside = true;
    dy_share();
    pthread_mutex_lock(&dy_pool.lock);
    while (dy_pool.busy) {
#ifdef DY_MOTORS
        if (!dy_virtual) { // the rules hold while the others finish
            pthread_mutex_unlock(&dy_pool.lock);
            DY_LOOK();
            pthread_mutex_lock(&dy_pool.lock);
            if (!dy_pool.busy) break;
            struct timespec t;
            clock_gettime(CLOCK_REALTIME, &t);
            t.tv_nsec += 5000000;
            if (t.tv_nsec >= 1000000000) t.tv_nsec -= 1000000000, t.tv_sec++;
            pthread_cond_timedwait(&dy_pool.done, &dy_pool.lock, &t);
            continue;
        }
#endif
        pthread_cond_wait(&dy_pool.done, &dy_pool.lock);
    }
    dy_inside = false;
    dy_live += dy_pool.live;
    dy_pool.live = 0;
    if (dy_pool.now > dy_virtual_now) dy_virtual_now = dy_pool.now;
    pthread_mutex_unlock(&dy_pool.lock);
    if (dy_failed) dy_stop();
}
#endif

#ifdef DY_IN_TURN
// one thread: the pieces of a parallel loop run one after the other
typedef void (*dy_body)(void *, int64_t, int64_t);
static void dy_parallel(dy_body f, void *c, int64_t n) {
    if (n > 0) f(c, 0, n);
}
#endif

// ---- tests ----

// `program_ends()` and `program_crashes()` in a test
#ifdef DY_MOTORS
#define dy_program_over(crash) dy_shut_down(crash)
#else
#define dy_program_over(crash) ((void)0)
#endif

#ifdef DY_BARE
static DY_COLD void dy_assert_fail(const char *loc, const char *text, dy_str *a, dy_str *b) {
    dy_shut_down(true);
    dy_say("panic at ");
    dy_say(loc);
    dy_say(": assert ");
    dy_say(text);
    if (a) {
        dy_say("\n    left:  ");
        dy_put(a->p, a->len);
        dy_say("\n    right: ");
        dy_put(b->p, b->len);
    }
    dy_say("\n");
    dy_stop();
}
#else
static DY_COLD void dy_assert_fail(const char *loc, const char *text, dy_str *a, dy_str *b) {
    if (!DY_FIRST()) dy_stop();
    fflush(stdout);
    DY_SAY("%s%s: assert %s\n", dy_testing ? "  " : "panic at ", loc, text);
    if (a) DY_SAY("    left:  %.*s\n    right: %.*s\n", (int)a->len, a->p, (int)b->len, b->p);
    dy_stop();
}

typedef struct { const char *name; dy_unit (*run)(void); } dy_test;
#ifdef DY_GIVEN
static void dy_given_reset(void); // forgets what the last test gave the sensors
static void dy_given_notes(void);
// The usual reason for a test that fails right after `given ... = none`.
static void dy_held(const char *name, double good) {
    const char *unit = good < 1 ? "ms" : "s";
    double n = good < 1 ? good * 1000 : good;
    fprintf(stderr, "  %s: it was given `none` and still gave its last reading, which is good for %g %s. `sleep(%g%s)` after the `given` lets it get old\n", name, n, unit, n, unit);
}
#endif
#ifdef DY_RULES
static void dy_rules_report(void);
static void dy_rule_untried(bool *any, const char *where, const char *rule) {
    if (!*any) printf("\nno test made these rules stop their motor:\n");
    *any = true;
    printf("  %s  %s\n", where, rule);
}
#endif
static int dy_run_tests(const dy_test *t, int n) {
    static volatile int failed;
    static volatile int i;
    dy_testing = dy_virtual = true;
    for (i = 0; i < n; i++) {
        dy_live = 0;
        dy_virtual_now = 0;
#ifdef DY_GIVEN
        dy_given_reset();
#endif
#ifdef DY_SETTINGS
        dy_settings_reset();
#endif
#ifdef DY_IO
        dy_io_reset();
#endif
#ifdef DY_MOTORS
        dy_motors_reset();
        dy_ended = dy_finished = dy_checking = dy_due = false;
#endif
        if (dy_arenas) { // the last test stopped inside one
            dy_arenas = 1;
            dy_arena_out((dy_mark){0});
        }
        if (setjmp(dy_test_exit) == 0) {
            t[i].run();
            dy_shut_down(false);
#ifdef DY_NET
            dy_net_done();
#endif
            if (dy_live != 0) {
                fprintf(stderr, "  %lld blocks of memory were not freed\n", (long long)dy_live);
                longjmp(dy_test_exit, 1);
            }
            printf("ok    %s\n", t[i].name);
        } else {
#ifdef DY_GIVEN
            dy_given_notes();
#endif
            printf("FAIL  %s\n", t[i].name);
            failed++;
        }
        fflush(stdout);
    }
    printf("\n%d passed, %d failed\n", n - failed, failed);
#ifdef DY_RULES
    dy_rules_report();
#endif
    return failed != 0;
}

static int dy_finish(void) {
    dy_shut_down(false);
    fflush(stdout);
    if (getenv("DYNO_LEAKS") && dy_live != 0) {
        fprintf(stderr, "%lld blocks of memory were not freed\n", (long long)dy_live);
        return 99;
    }
    return 0;
}
#endif

// ---- a library ----

// `dyno lib` builds the program without a `main`. The first call from C starts
// what `main` starts, and the thread it comes from is the only one that may call.
#ifdef DY_LIB
#if defined(_WIN32)
static DWORD dy_caller;
#define DY_CALLER() GetCurrentThreadId()
#define DY_SAME(a, b) ((a) == (b))
#elif !defined(DY_HOST_CLOCK)
#include <pthread.h>
static pthread_t dy_caller;
#define DY_CALLER() pthread_self()
#define DY_SAME(a, b) pthread_equal(a, b)
#else
static int dy_caller;
#define DY_CALLER() 0
#define DY_SAME(a, b) true
#endif
static bool dy_started;

static void dy_enter(const char *name) {
    if (!dy_started) {
        dy_started = true;
        dy_caller = DY_CALLER();
#ifndef DY_SIM // Python has the signals, and a handler can't call its functions
        dy_begin();
#endif
    }
    DY_IF_NOT(DY_SAME(dy_caller, DY_CALLER())) dy_panic(name, "called from a second thread, and a library is called from one");
#ifdef DY_MOTORS
    DY_LOOK();
#endif
}

// In a library these three have its name in front, so that two libraries can
// be in one program: `gripper_dyno_look`. Its header gives the short names.
#ifndef DY_API
#define DY_API(name) dyno_##name
#endif

void DY_API(look)(void) { dy_enter("dyno_look"); }

void DY_API(stop)(void) {
    if (!dy_started) return;
    dy_enter("dyno_stop");
    dy_shut_down(false);
#ifndef DY_BARE
    fflush(stdout);
#endif
}

// What is above the library failed and may take long over saying so. From any
// other thread this does nothing: the one that calls is still at work.
void DY_API(failed)(void) {
    if (!dy_started || !DY_SAME(dy_caller, DY_CALLER())) return;
    dy_shut_down(true);
#ifndef DY_BARE
    fflush(stdout);
#endif
}
#endif
