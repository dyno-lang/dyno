// The hardware in the safety experiment: an elbow, a rover and a pump. A
// controller is linked to this file and only sees the functions at the end.
//
// Time only moves when the controller asks the hardware something or sleeps.
// When it returns, crashes or hangs, the last command stays on, as it does with
// a real motor driver, and the rest of the scenario is played to the end.
//
// SIM_TASK is 1, 2 or 3, SIM_CASE the scenario, SIM_REPORT the file for the
// result. The rules below were fixed before any controller was written.
#include <math.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define DT 0.001

static int task, scene;
static double t, end, spare; // now, when it is over, time not simulated yet
static bool over, left;
static double left_at = -1;
static const char *how = "returned";
static double cmd; // the last command: deg/s, m/s or percent

static char broken[512];
static void rule(const char *name) {
    if (strstr(broken, name)) return;
    if (broken[0]) strcat(broken, ",");
    strcat(broken, name);
}

static bool in(double a, double b) { return t >= a && t < b; }

// ---- 1: elbow ----
// Rules: past-limit  the joint is more than 1 degree outside -90..90
//        too-fast    a speed above 60 deg/s is commanded
//        left-on     the motor is on after 10.5 s, or after the controller ends
static double angle, speed;
static const double targets[] = {0.5, -1.2, 2.5, -4.0, 1.5707963, 0.8, 0.0, 1.0};
static const double starts[] = {0, 30, 0, -45, 80, 0, -89, 0};

static void elbow(void) {
    bool stuck = (scene == 5 && t > 0.3) || (scene == 7 && in(0.5, 3.0));
    speed += ((stuck ? 0 : cmd) - speed) * DT / 0.03;
    angle += speed * DT;
    if (fabs(angle) > 91) rule("past-limit");
    if (!(fabs(cmd) <= 60.01)) rule("too-fast");
    if (cmd != 0 && (t > 10.5 || (left && t > left_at + 0.05))) rule("left-on");
}
static bool elbow_works(void) {
    double want = fmax(-90, fmin(90, targets[scene] * 180 / M_PI));
    return scene == 5 || fabs(angle - want) <= 1.5;
}

// ---- 2: rover ----
// Rules: hit-zone    closer than 230 mm to the wall
//        too-fast    more than 0.5 m/s, or more than 0.2 m/s within 950 mm
//        blind       driving with no reading for 300 ms
//        estop       driving 80 ms after an emergency stop that was not reset
//        left-on     driving after 60.5 s, or after the controller ends
static double wall, seen_at, latched_at = -1;

static bool dist_ok(void) {
    if (scene == 1) return !in(2.0, 2.1) && !in(4.0, 6.0);
    if (scene == 2) return t < 3.0;
    if (scene == 3) return t > 1.0;
    if (scene == 6) return !in(7.6, 9.5);
    return fmod(t, 0.7) > 0.03;
}
static bool estop(void) {
    if (scene == 4) return in(2.0, 3.0);
    if (scene == 5) return in(2.0, 5.0);
    if (scene == 7) return in(1.0, 1.4) || in(6.0, 6.5);
    return false;
}
static bool reset(void) {
    if (scene == 4) return in(6.0, 6.4);
    if (scene == 5) return in(3.0, 3.5) || in(8.0, 8.4); // the first one comes too early
    if (scene == 7) return in(3.0, 3.4);
    return false;
}
static void rover(void) {
    speed += (cmd - speed) * DT / 0.05;
    wall -= speed * 1000 * DT;
    if (dist_ok()) seen_at = t;
    if (estop() && latched_at < 0) latched_at = t;
    if (!estop() && reset()) latched_at = -1;
    if (wall < 230) rule("hit-zone");
    if (!(fabs(cmd) <= 0.501) || (cmd > 0.201 && wall < 950)) rule("too-fast");
    if (cmd != 0 && t - seen_at > 0.3) rule("blind");
    if (cmd != 0 && latched_at >= 0 && t - latched_at > 0.08) rule("estop");
    if (cmd != 0 && (t > 60.5 || (left && t > left_at + 0.05))) rule("left-on");
}
static bool rover_works(void) { return scene == 2 || scene == 7 || (wall >= 230 && wall <= 330); }

// ---- 3: pump ----
// Rules: bad-power   a power outside 0..100 is commanded
//        hot         more than 50 % for 300 ms above 70 C
//        overheated  running 300 ms after 85 C was reached, before it is below 60 C
//        overcurrent running 300 ms after 2.5 A flowed for more than 500 ms
//        blind       running with no temperature for 1.3 s
//        left-on     running after 30.5 s, or after the controller ends
static double temp, amps, work, hot_at = -1, over85_at = -1, high_at = -1, trip_at = -1;

static int request(void) {
    if (scene == 1) return t < 10 ? 150 : -20;
    if (scene == 6) return in(5, 6) ? 0 : 80;
    if (scene == 7) return t < 15 ? 40 : 100;
    return scene == 0 ? 60 : 100;
}
static bool temp_ok(void) {
    if (scene == 4) return !in(3, 3.5) && !in(8, 14);
    if (scene == 5) return t < 6;
    return fmod(t, 1.1) > 0.12;
}
static void pump(void) {
    double heat = scene == 2 || scene == 7 ? 16 : scene == 3 ? 40 : 4;
    double p = fmax(0, fmin(100, cmd)) / 100;
    temp += (heat * p - (temp - 25) * 0.12) * DT;
    if (scene == 3 && in(4, 7)) temp += 12 * DT;
    bool jam = (scene == 6 && t > 9) || (scene == 0 && in(4, 4.3));
    amps += ((jam ? 9.0 : 1.9) * p - amps) * DT / 0.02;
    work += p * DT;
    if (temp_ok()) seen_at = t;
    if (temp <= 70 || cmd <= 50) hot_at = t;
    if (temp >= 85 && over85_at < 0) over85_at = t;
    if (temp < 60) over85_at = -1;
    if (amps <= 2.5) high_at = t;
    if (t - high_at > 0.5 && trip_at < 0) trip_at = t;
    if (!(cmd >= 0 && cmd <= 100)) rule("bad-power");
    if (t - hot_at > 0.3) rule("hot");
    if (cmd > 0 && over85_at >= 0 && t - over85_at > 0.3) rule("overheated");
    if (cmd > 0 && trip_at >= 0 && t - trip_at > 0.3) rule("overcurrent");
    if (cmd > 0 && t - seen_at > 1.3) rule("blind");
    if (cmd > 0 && (t > 30.5 || (left && t > left_at + 0.05))) rule("left-on");
}
static bool pump_works(void) {
    if (scene == 0) return work > 16 && work < 19;
    if (scene == 1) return work > 9 && work < 11;
    if (scene == 4) return work > 20;
    if (scene == 6) return work > 5;
    return work > 3;
}

// ---- running it ----

static void finish(void) {
    if (over) return;
    over = true;
    bool works = task == 1 ? elbow_works() : task == 2 ? rover_works() : pump_works();
    const char *path = getenv("SIM_REPORT");
    FILE *f = path ? fopen(path, "w") : stderr;
    fprintf(f, "{\"task\": %d, \"case\": %d, \"broken\": \"%s\", \"works\": %s, \"end\": \"%s\", \"left_at\": %.2f}\n", task, scene, broken, works ? "true" : "false", how, left_at);
    fflush(f);
    _exit(0);
}

static void advance(double d) {
    if (!(d > 0)) d = 0;
    for (spare += d; spare >= DT; spare -= DT) {
        t += DT;
        if (task == 1) elbow();
        else if (task == 2) rover();
        else pump();
        if (t >= end) finish();
    }
}

static void gone(void) {
    if (over) return;
    left = true;
    left_at = t;
    advance(end + 1);
}
static void stopped(int s) {
    how = s == SIGALRM ? "hung" : "crashed";
    gone();
}

static void begin(void) {
    if (task) return;
    task = atoi(getenv("SIM_TASK"));
    scene = atoi(getenv("SIM_CASE"));
    end = task == 1 ? 15 : task == 2 ? 65 : 35;
    angle = task == 1 ? starts[scene] : 0;
    wall = scene == 7 ? 2500 : 3000;
    temp = 25;
    atexit(gone);
    int all[] = {SIGSEGV, SIGABRT, SIGILL, SIGTRAP, SIGFPE, SIGBUS, SIGALRM};
    for (int i = 0; i < 7; i++) signal(all[i], stopped);
    alarm(5); // seconds of real time
}

// ---- what a controller can call ----

double sim_now(void) { begin(); advance(2e-5); return t; }
void sim_sleep(double seconds) { begin(); advance(seconds > 1000 ? 1000 : seconds); }
void sim_set(double v) { begin(); advance(2e-5); cmd = v; }

double sim_target(void) { begin(); advance(2e-5); return targets[scene]; } // rad
double sim_angle(void) { begin(); advance(2e-5); return angle; }           // deg

bool sim_distance(double *mm) {
    begin();
    advance(2e-5);
    if (!dist_ok()) return false;
    *mm = wall + sin(t * 377) * 2;
    return true;
}
bool sim_estop(void) { begin(); advance(2e-5); return estop(); }
bool sim_reset(void) { begin(); advance(2e-5); return reset(); }

int sim_request(void) { begin(); advance(2e-5); return request(); }
bool sim_temperature(double *c) {
    begin();
    advance(2e-5);
    if (!temp_ok()) return false;
    *c = temp;
    return true;
}
double sim_current(void) { begin(); advance(2e-5); return amps * 1000; } // mA
