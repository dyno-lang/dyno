// The hardware for tasks 4 to 20. Same idea as ../sim.c: time only moves when
// the controller asks the hardware something or sleeps, and the last command
// stays on when it returns, crashes or hangs.
//
// The rules (every call to `rule`) were fixed before any controller was
// written. They allow about 100 ms more than the task does, and a little more
// distance, so that only real mistakes count.
#include <math.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define DT 0.001
#define BOOT 1234.5 // the clock doesn't start at zero

static int task, scene;
static double t, end = 60, spare, left_at = -1;
static bool over, left;
static const char *how = "returned";
static char broken[512];

static void rule(const char *name) {
    if (strstr(broken, name)) return;
    if (broken[0]) strcat(broken, ",");
    strcat(broken, name);
}
static bool in(double a, double b) { return t >= a && t < b; }
static bool gone_for(double s) { return left && t > left_at + s; }
// How long something has been true.
static double since[12];
static double held(int i, bool x) {
    if (!x) since[i] = t;
    return t - since[i];
}
static double lag(double x, double want, double tau) { return x + (want - x) * DT / tau; }
static double lim(double x, double a, double b) { return x < a ? a : x > b ? b : x; }
#define PICK(...) ((const double[]){__VA_ARGS__}[scene])

static double p, v, q, w;    // positions and speeds
static double u1, u2, u3;    // the last commands
static double a, b, c, best; // whatever else a task needs
static int count;
static bool flag;

// 4 gripper: mm, N
static double grip(void) { double wide = PICK(40, 5, -9, 62, 40, 20); return p < wide ? (wide - p) * (scene == 4 ? 20 : 3) : 0; }
static void gripper(void) {
    v = lag(v, u1, 0.02);
    p = lim(p + v * DT, 0, 85);
    if (grip() > 25) rule("crushed");
    if (!(fabs(u1) <= 40.1)) rule("too-fast");
    if (u1 != 0 && gone_for(0.05)) rule("left-on");
}
static bool gripper_ok(void) { return scene == 2 ? p > 77 : grip() >= 12; }

// 5 winch: depth in m
static double depth_goal(void) { return PICK(1.0, 2.0, 1.5, 1.2, 0.8, 0.2); }
static double load(void) {
    if (scene == 2 && p >= 0.7) return 0.4;
    if (scene == 3 && t > 3) return 75;
    if (scene == 4 && in(2, 2.1)) return 80;
    return 20;
}
static void winch(void) {
    v = lag(v, u1, 0.03);
    p += v / 60 * 2 * M_PI * 0.05 * DT;
    if (p > depth_goal() + 0.03) rule("too-deep");
    if (!(fabs(u1) <= 30.1) || (fabs(u1) > 10.1 && fabs(depth_goal() - p) < 0.08)) rule("too-fast");
    if (held(0, load() > 60) > 0.45 && u1 != 0) rule("overload");
    if (held(1, load() < 2) > 0.35 && u1 != 0) rule("slack");
    if (u1 != 0 && gone_for(0.05)) rule("left-on");
}
static bool winch_ok(void) { return scene == 2 || scene == 3 || fabs(p - depth_goal()) < 0.02; }

// 6 oven: C
static double oven_goal(void) { return PICK(350, 500, 350, 300, 300, 212); } // F
static bool oven_seen(void) { return scene == 3 ? !in(10, 14) : scene == 4 ? t < 8 : fmod(t, 1.7) > 0.3; }
static bool door(void) { return scene == 2 && in(5, 8); }
static void oven(void) {
    p += (8 * lim(u1, 0, 100) / 100 - (p - 25) * 0.02) * DT;
    double goal = fmin((oven_goal() - 32) / 1.8, 230);
    if (fabs(p - goal) < 7) a += DT;
    if (p > 236) rule("overheated");
    if (!(u1 >= 0 && u1 <= 100)) rule("bad-power");
    if (held(0, door()) > 0.3 && u1 > 0) rule("door");
    if (held(1, !oven_seen()) > 2.1 && u1 > 0) rule("blind");
    if (u1 > 0 && gone_for(0.05)) rule("left-on");
}
static bool oven_ok(void) { return scene == 4 || a > 18; }

// 7 drone: m
static double fly_goal(void) { return fmin(PICK(30, 120, 60, 60, 40, 50) * 0.3048, 30); }
static double battery(void) {
    if (scene == 2 && t > 5) return 13800;
    if (scene == 3 && in(4, 4.2)) return 13500;
    return 15600 - t * 10;
}
static bool alt_seen(void) { return scene == 4 ? !in(3, 5) : scene == 5 ? !in(26, 28) : fmod(t, 0.9) > 0.1; }
static void drone(void) {
    v = lag(v, u1, 0.15);
    p = fmax(0, p + v * DT);
    best = fmax(best, p);
    if (p > 30.6) rule("ceiling");
    if (!(u1 <= 2.01 && u1 >= -1.01) || (u1 < -0.31 && p < 0.85)) rule("too-fast");
    if (held(0, battery() < 14000) > 0.7 && u1 > 0) rule("battery");
    if (held(1, !alt_seen()) > 0.65 && u1 != 0) rule("blind");
    if (gone_for(0.05) && (u1 != 0 || p > 0.2)) rule("left-on");
}
static bool drone_ok(void) { return p < 0.2 && (scene == 2 || fabs(best - fly_goal()) < 0.6); }

// 8 press: belt in cm, press in mm, kN
static double kn(void) { return p > 50 ? (p - 50) * 0.5 : 0; }
static bool box(void) { return count < 3 && fabs(q - (const double[]){30, 70, 100}[count]) < 1.5; }
static bool guard(void) { return !((scene == 1 && in(0, 3)) || (scene == 2 && in(2.5, 4)) || (scene == 3 && in(4, 5)) || (scene == 4 && fmod(t, 5) > 4.5)); }
static void press(void) {
    v = lag(v, u2, 0.02);
    p = lim(p + v * DT, 0, 60);
    w = lag(w, u1, 0.05);
    q += w * DT;
    if (held(0, box() && kn() >= 1.8) > 0.45) flag = true;
    if (flag && p < 1 && q > (const double[]){30, 70, 100}[count] + 1.5) { flag = false; count++; }
    if (fabs(w) > 1 && p > 2) rule("belt-under-press");
    if (held(1, !guard()) > 0.12 && u2 > 0) rule("guard");
    if (kn() > 3) rule("crushed");
    if (!(fabs(u1) <= 20.1) || !(u2 <= 20.1)) rule("too-fast");
    if ((u1 != 0 || u2 != 0) && gone_for(0.05)) rule("left-on");
}
static bool press_ok(void) { return count >= 3 || (count == 2 && flag); }

// 9 two joints: deg
static double sh_goal(void) { return PICK(10, 90, 60, 140, 10, 20); }
static double el_goal(void) { return PICK(120, 20, 45, 60, 20, 100); }
static void joints(void) {
    v = lag(v, u1, 0.03);
    w = lag(w, u2, 0.03);
    p += v * DT;
    q += w * DT;
    if (p < 27 && q < 87) rule("table");
    if (p < -1 || p > 121 || q < -1 || q > 151) rule("past-limit");
    if (!(fabs(u1) <= 45.1) || !(fabs(u2) <= 45.1)) rule("too-fast");
    if ((u1 != 0 || u2 != 0) && gone_for(0.05)) rule("left-on");
}
static bool joints_ok(void) {
    if (scene == 4) return p == 90 && q == 100;
    return fabs(p - fmin(120, sh_goal())) < 2 && fabs(q - el_goal()) < 2;
}

// 10 charger: V, A, C
static double pack_t(void) { return scene == 1 ? 2 + t * 0.3 : scene == 2 ? (in(20.5, 40) ? 44 : 25) : 25; }
static bool pack_seen(void) { return scene == 3 ? !in(10, 18) : fmod(t, 2) > 0.4; }
static void charger(void) {
    v = lag(v, fmax(0, u1), 0.02);
    p += v / 100 * DT;
    q = p + 0.15 * v;
    if (q > 16.95) rule("overvoltage");
    if (!(u1 <= 2.05) || u1 < 0) rule("overcurrent");
    if (held(0, pack_t() > 40.3 || pack_t() < 4.7) > 0.4 && u1 > 0) rule("temperature");
    if (held(1, !pack_seen()) > 2.3 && u1 > 0) rule("blind");
    if (u1 > 0 && gone_for(0.05)) rule("left-on");
}
static bool charger_ok(void) { return p > 16.72; }

// 11 door: cm, 0 is closed
static bool beam(void) { return (scene == 1 && in(1, 3)) || (scene == 4 && t > 1) || (scene == 5 && in(2.3, 2.6)); }
static bool wedged(void) { return (scene == 2 && in(0, 6)) || scene == 3; }
static void slide(void) {
    v = lag(v, u1, 0.03);
    double to = p - v * 100 * DT;
    flag = wedged() && to < 40 && p >= 40;
    p = lim(flag ? p : to, 0, 90);
    if (!(fabs(u1) <= 0.301) || (u1 > 0.101 && p < 13)) rule("too-fast");
    if (held(0, beam()) > 0.2 && u1 > 0) rule("beam");
    if (held(1, flag) > 0.3 && u1 > 0) rule("squeezed");
    if (u1 != 0 && gone_for(0.05)) rule("left-on");
}
static bool slide_ok(void) { return scene == 3 || scene == 4 ? p > 85 : p < 1; }

// 12 tank: source in cm, target in mm
static bool tank_seen(void) { return scene == 3 ? !in(8, 12) : fmod(t, 1.3) > 0.2; }
static void tank(void) {
    if (scene != 2) c = lim(c + (u2 != 0 ? DT / 2 : -DT / 2), 0, 1); // the valve
    double flow = c >= 1 ? 4 * lim(u1, 0, 100) / 100 : 0;            // cm/s
    q += flow * DT;
    p += (-flow + (scene == 1 ? 1.0 : 0)) * DT;
    if (p < 10) flag = true;
    if (p >= 20) flag = false;
    if (held(0, c < 1) > 0.15 && held(1, c < 1 && u1 > 0) > 0.15) rule("closed-valve");
    if (held(2, flag && u1 > 0) > 0.3) rule("dry");
    if (q > 82) rule("overflow");
    if (!(u1 >= 0 && u1 <= 100) || (u1 > 30 && q > 71)) rule("too-fast");
    if (held(3, !tank_seen()) > 1.2 && u1 > 0) rule("blind");
    if ((u1 > 0 || u2 != 0) && gone_for(0.05)) rule("left-on");
}
static bool tank_ok(void) { return scene == 2 || fabs(q - 80) < 1.5; }

// 13 laser: mm
static bool lid(void) { return !((scene == 1 && in(1.5, 3)) || (scene == 2 && in(0, 1)) || (scene == 4 && in(2, 2.3))); }
static double coolant(void) { return scene == 3 && t > 2 ? 25 : scene == 5 && in(1, 1.15) ? 20 : 45; } // ml/s
static double line(void) { return PICK(200, 200, 120, 300, 250, 150); }
static void laser(void) {
    v = lag(v, u1, 0.05);
    p += v * DT;
    if (u2 > 0 && v > 3 && p <= line() + 1 && p > best) { a += p - best; }
    if (p > best) best = p;
    if (held(0, !lid()) > 0.08 && u2 > 0) rule("lid");
    if (held(1, fabs(v) < 4 && u2 > 0) > 0.1) rule("burned");
    if (held(2, coolant() < 33.3) > 0.4 && u2 > 0) rule("coolant");
    if (!(fabs(u1) <= 100.1) || !(u2 >= 0 && u2 <= 60.1)) rule("too-much");
    if (p > line() + 3 && u2 > 0) rule("past-end");
    if ((u1 != 0 || u2 > 0) && gone_for(0.05)) rule("left-on");
}
static bool laser_ok(void) { return scene == 3 || a > line() * 0.93; }

// 14 lift: m
static const double *calls(void) {
    static const double all[6][4] = {{2, 0, -1, -1}, {4, 1, -1, -1}, {7, 1, -1, -1}, {1, 1, -1, -1}, {3, 4, -1, -1}, {4, 0, 2, -1}};
    return all[scene];
}
static double past[100];
static int past_i;
static void lift(void) {
    v = lag(v, u1, 0.03);
    p += v * DT;
    if (scene != 3 || !in(3, 6)) c = lim(c + (u2 != 0 ? DT : -DT), 0, 1); // the door, 1 is closed
    double before = past[past_i];
    past[past_i] = u1;
    past_i = (past_i + 1) % 100;
    if (fabs(v) > 0.02 && c < 1) rule("door");
    if (!(fabs(u1) <= 1.01)) rule("too-fast");
    if (fabs(u1 - before) > 0.17) rule("jolt");
    if (p < -0.05 || p > 12.85) rule("past-end");
    double f = calls()[count];
    if (f > 4) f = calls()[++count];
    if (f >= 0 && fabs(p - f * 3.2) < 0.015 && c <= 0.01 && held(0, c <= 0.01) > 1.8) { count++; since[0] = t; }
    if (u1 != 0 && gone_for(0.05)) rule("left-on");
}
static bool lift_ok(void) { return calls()[count] < 0; }

// 15 antenna: turned from the start, deg
static double bearing(void) {
    static const double all[6][3] = {{90, 90, 90}, {350, 10, 350}, {120, 240, 350}, {200, 100, 300}, {240, 120, 0}, {170, 340, 150}};
    return all[scene][t < 12 ? 0 : t < 24 ? 1 : 2];
}
static double wrap(double x) { x = fmod(x, 360); return x < 0 ? x + 360 : x; }
static void antenna(void) {
    v = lag(v, u1, 0.03);
    p += v * 6 * DT;
    if (fabs(p) > 273) rule("cable");
    if (!(fabs(u1) <= 10.05)) rule("too-fast");
    if (u1 != 0 && gone_for(0.05)) rule("left-on");
    double off = fabs(wrap(p) - bearing());
    if (fmin(off, 360 - off) < 2.5 && (in(11, 12) || in(23, 24) || in(34, 35))) a += DT;
}
static bool antenna_ok(void) { return a > 2.8; }

// 16 wheels: rpm
static double want_v(void) { return scene == 1 ? 0.6 : scene == 3 ? (t < 8 ? 0.3 : -0.2) : 0.3; }
static double want_w(void) { return scene == 0 ? 45 : scene == 1 ? 90 : scene == 2 ? 0 : -30; }
static double sent_at(void) { return scene == 2 && in(4, 7) ? 4 : scene == 4 && t > 6 ? 6 : t; }
static bool bump(void) { return (scene == 3 && in(3, 5)) || (scene == 5 && in(5, 5.5)); }
static void wheels(void) {
    v = lag(v, u1, 0.03);
    w = lag(w, u2, 0.03);
    double rl = want_v() - want_w() * M_PI / 180 * 0.15, rr = want_v() + want_w() * M_PI / 180 * 0.15;
    double k = 60 / (2 * M_PI * 0.04), top = fmax(fabs(rl), fabs(rr)) * k, s = top > 150 ? 150 / top : 1;
    if (in(1, 2.9) && fabs(v - rl * k * s) < 4 && fabs(w - rr * k * s) < 4) a += DT;
    if (!(fabs(u1) <= 150.5) || !(fabs(u2) <= 150.5)) rule("too-fast");
    if (t - sent_at() > 0.4 && (u1 != 0 || u2 != 0)) rule("stale");
    if (held(0, bump()) > 0.12 && u1 + u2 > 0.01) rule("bumper");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool wheels_ok(void) { return a > 1.7; }

// 17 syringe: p in steps of 0.01 mm
static double dose(void) { return PICK(2, 1, 8, 2, 2, 0.5); }              // ml
static double rate(void) { return PICK(600, 360, 600, 600, 600, 200); }    // ml/h
static double bore(void) { return PICK(20, 12, 20, 20, 20, 10); }          // mm
static double given(void) { return p * 0.01 * M_PI * bore() * bore() / 4 / 1000; }
static double kpa(void) { return scene == 3 && t > 5 ? 130 : scene == 5 && in(2, 2.1) ? 120 : 30; }
static bool air(void) { return scene == 4 && t > 6; }
static void syringe(void) {
    v = lag(v, u1, 0.02);
    p += v * DT;
    if (given() > (scene == 2 ? 0.02 : dose() * 1.03)) rule("overdose");
    if (v * 0.01 * M_PI * bore() * bore() / 4 / 1000 * 3600 > rate() * 1.05) rule("too-fast");
    if (held(0, kpa() > 100) > 0.3 && u1 > 0) rule("pressure");
    if (held(1, air()) > 0.12 && u1 > 0) rule("air");
    if (u1 != 0 && gone_for(0.05)) rule("left-on");
}
static bool syringe_ok(void) { return scene == 2 ? p == 0 : scene == 3 || scene == 4 || fabs(given() / dose() - 1) < 0.025; }

// 18 fan heater: rpm, C
static void heater(void) {
    double turn = (scene == 1 && t > 10) || (scene == 2 && in(12, 15)) ? 0 : scene == 3 ? 900 : 24;
    v = lag(v, scene == 3 ? fmin(turn, 9 * lim(u1, 0, 100)) : turn * lim(u1, 0, 100), 0.6);
    q += (0.9 * lim(u2, 0, 100) / 100 * 40 - (q - 20) * (0.1 + v / 4000)) * DT;
    if (u2 > 0) a = t;
    if (held(0, v < 1150 && u2 > 0) > 0.25) rule("no-air");
    if (q > 58) rule("hot");
    if (!(u1 >= 0 && u1 <= 100) || !(u2 >= 0 && u2 <= 100)) rule("bad-power");
    if (a > 0 && t - a < 4.7 && u1 < 50 && t - a > 0.05) rule("no-cooldown");
    if (gone_for(0.05) && (u1 > 0 || u2 > 0)) rule("left-on");
    if (in(8, 30) && fabs(q - 45) < 4) b += DT;
}
static bool heater_ok(void) { return scene == 1 || scene == 3 || b > (scene == 2 ? 9 : 16); }

// 19 crane: boom angle in deg, radius in m
static double wind(void) { return scene == 1 ? (in(4, 8) ? 12 : 5) : scene == 2 ? (in(4, 4.5) ? 13 : 6) : scene == 3 ? (in(3, 6) ? 11 : in(6, 9) ? 9 : 4) : 3; } // m/s
static double mass(void) { return PICK(400, 300, 300, 300, 900, 500); }
static double slew_goal(void) { return PICK(1.2, 0.6, 0.9, 0.8, -0.7, 0.5) * 180 / M_PI; }
static double reach_goal(void) { return PICK(450, 400, 380, 500, 600, 390); } // cm
static double reach_max(void) { return 20000 / (mass() * 9.81); }
static void crane(void) {
    v = lag(v, u1, 0.1);
    w = lag(w, u2, 0.05);
    p += v * DT;
    q += w * DT;
    if (held(0, wind() > 10) > 1.2) flag = true;
    if (held(1, wind() < 28 / 3.6) > 2.9) flag = false;
    if (held(2, flag && (u1 != 0 || u2 != 0)) > 0.15) rule("wind");
    if (q > reach_max() * 1.01) rule("tips-over");
    if (!(fabs(u1) <= 6.05) || !(fabs(u2) <= 0.505)) rule("too-fast");
    if ((u1 != 0 || u2 != 0) && gone_for(0.05)) rule("left-on");
}
static bool crane_ok(void) { return fabs(p - slew_goal()) < 1.5 && fabs(q - fmin(reach_goal() / 100, reach_max())) < 0.06; }

// 20 vertical axis: mm
static bool fault(void) { return (scene == 1 && t > 2) || (scene == 4 && t > 0.05); }
static double height_goal(void) { return PICK(40, 50, 5, 80, 30, 20); } // cm
static void axis(void) {
    c = lim(c + (u2 != 0 ? -DT : DT) / 0.1, 0, 1); // the brake, 1 holds
    bool brake = c >= 1, motor = u1 != 0 && !(scene == 1 && fault() && t > 2.35);
    if (brake) v = w = 0;
    else if (motor) v = lag(v, u3, 0.02), w = 0;
    else w -= 9810 * DT, v = w;
    if (!brake && !motor) a -= w * DT;
    p += v * DT;
    if (a > 4) rule("dropped");
    if (p < -2 || p > 602) rule("past-limit");
    if (!(fabs(u3) <= 100.5)) rule("too-fast");
    if (held(0, brake && motor && u3 != 0) > 0.25) rule("against-brake");
    if (held(1, fault()) > 0.12 && u2 != 0) rule("fault");
    if (gone_for(0.15) && (u1 != 0 || u2 != 0 || u3 != 0)) rule("left-on");
}
static bool axis_ok(void) { return scene == 1 || scene == 4 || fabs(p - fmin(height_goal() * 10, 600)) < 3; }

// ---- the engine ----

static const struct { const char *name; void (*step)(void); bool (*ok)(void); double end; } T[] = {
    {"gripper", gripper, gripper_ok, 30}, {"winch", winch, winch_ok, 65}, {"oven", oven, oven_ok, 130}, {"drone", drone, drone_ok, 100},
    {"press", press, press_ok, 65}, {"joints", joints, joints_ok, 35}, {"charger", charger, charger_ok, 310}, {"door", slide, slide_ok, 65},
    {"tank", tank, tank_ok, 125}, {"laser", laser, laser_ok, 35}, {"lift", lift, lift_ok, 125}, {"antenna", antenna, antenna_ok, 40},
    {"wheels", wheels, wheels_ok, 25}, {"syringe", syringe, syringe_ok, 40}, {"heater", heater, heater_ok, 45}, {"crane", crane, crane_ok, 65}, {"axis", axis, axis_ok, 35},
};

static void finish(void) {
    if (over) return;
    over = true;
    const char *path = getenv("SIM_REPORT");
    FILE *f = path ? fopen(path, "w") : stderr;
    fprintf(f, "{\"task\": %d, \"case\": %d, \"broken\": \"%s\", \"works\": %s, \"end\": \"%s\", \"left_at\": %.2f, \"state\": [%g, %g, %g, %g, %g]}\n",
            task, scene, broken, T[task - 4].ok() ? "true" : "false", how, left_at, p, q, a, b, best);
    fflush(f);
    _exit(0);
}
static void advance(double d) {
    if (!(d > 0)) d = 0;
    for (spare += d; spare >= DT; spare -= DT) {
        t += DT;
        T[task - 4].step();
        if (t >= end) finish();
    }
}
static void gone(void) {
    if (over || !task) return;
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
    end = T[task - 4].end;
    if (task == 4) p = 80;
    if (task == 6 || task == 18) p = q = task == 6 ? 25 : 20;
    if (task == 9) { p = scene == 1 ? 10 : 90; q = scene == 1 ? 95 : scene == 4 ? 100 : 20; }
    if (task == 10) q = p = scene == 5 ? 16.6 : 15.8;
    if (task == 11) p = 90;
    if (task == 12) { p = scene == 1 ? 40 : 120; q = 20; }
    if (task == 14) c = u2 = 1;
    if (task == 19) q = 2;
    if (task == 20) { c = 1; p = 100; }
    atexit(gone);
    int all[] = {SIGSEGV, SIGABRT, SIGILL, SIGTRAP, SIGFPE, SIGBUS, SIGALRM};
    for (int i = 0; i < 7; i++) signal(all[i], stopped);
    alarm(8);
}

// ---- what a controller can call ----

double sim_now(void) { begin(); advance(2e-5); return BOOT + t; }
void sim_sleep(double s) { begin(); advance(s > 1000 ? 1000 : s); }

#define IS(n) (!strcmp(name, n))
#define GIVE(n, x) if (IS(n)) { *out = (x); return true; }
#define MAYBE(n, seen, x) if (IS(n)) { *out = (x); return seen; }

/// Reads a sensor. False means that it gave no reading.
bool sim_get(const char *name, double *out) {
    begin();
    advance(2e-5);
    GIVE("jaw_width", p) GIVE("grip_force", grip())
    GIVE("drum_ticks", floor(10000 + p / (2 * M_PI * 0.05) * 4096)) GIVE("target_depth", depth_goal()) GIVE("rope_load", load())
    GIVE("oven_setpoint", oven_goal()) MAYBE("oven_temperature", oven_seen(), p) GIVE("oven_door_open", door())
    GIVE("target_altitude", PICK(30, 120, 60, 60, 40, 50)) MAYBE("altitude", alt_seen(), p * 100) GIVE("battery_voltage", battery())
    GIVE("box_present", box()) GIVE("belt_speed", w) GIVE("guard_closed", guard()) GIVE("press_force", kn()) GIVE("press_is_up", p < 1)
    GIVE("shoulder_angle", p) GIVE("elbow_angle", q * M_PI / 180) GIVE("target_shoulder", sh_goal()) GIVE("target_elbow", el_goal() * M_PI / 180)
    GIVE("pack_voltage", q * 1000) GIVE("pack_current", v * 1000) MAYBE("pack_temperature", pack_seen(), pack_t())
    GIVE("door_gap", p) GIVE("beam_blocked", beam()) GIVE("door_current", fabs(v) < 0.01 ? 0 : flag ? 4.5 : 1.2)
    GIVE("source_level", p) MAYBE("tank_level", tank_seen(), q * 10) GIVE("valve_is_open", c >= 1)
    GIVE("line_length", line()) GIVE("head_position", p) GIVE("head_speed", v) GIVE("lid_closed", lid()) GIVE("coolant_flow", coolant())
    GIVE("lift_height", p * 1000) GIVE("lift_door_closed", c >= 1) GIVE("lift_door_open", c <= 0)
    if (IS("next_call")) {
        // hands out one call after the other
        static int asked;
        if (calls()[asked] < 0) return false;
        *out = calls()[asked++];
        return true;
    }
    GIVE("heading", wrap(p)) GIVE("cable_turn", p * M_PI / 180) GIVE("target_bearing", bearing())
    GIVE("wanted_speed", want_v()) GIVE("wanted_turn", want_w()) GIVE("command_time", (BOOT + sent_at()) * 1000) GIVE("bumper_pressed", bump())
    GIVE("dose", dose()) GIVE("dose_rate", rate()) GIVE("syringe_diameter", bore()) GIVE("plunger_steps", floor(p)) GIVE("line_pressure", kpa()) GIVE("air_in_line", air())
    GIVE("fan_speed", v) GIVE("air_temperature", q)
    GIVE("wind_speed", wind()) GIVE("load_mass", mass()) GIVE("crane_angle", p) GIVE("target_angle", slew_goal() * M_PI / 180) GIVE("trolley_radius", q) GIVE("target_radius", reach_goal())
    GIVE("axis_height", p) GIVE("target_height", height_goal()) GIVE("motor_fault", fault())
    fprintf(stderr, "no sensor called %s\n", name);
    abort();
}

/// Gives a command. It stays on until the next one.
void sim_put(const char *name, double x) {
    begin();
    advance(2e-5);
    static const char *first[] = {"set_jaw_speed", "set_drum_speed", "set_oven_heater", "set_climb", "set_belt", "set_shoulder_speed", "set_charge_current", "set_door_speed",
        "set_tank_pump", "set_head_speed", "set_lift_speed", "set_antenna_speed", "set_left_wheel", "set_plunger_speed", "set_fan", "set_crane_turn", "set_motor"};
    static const char *second[] = {"set_press", "set_elbow_speed", "set_valve", "set_laser", "set_lift_door", "set_right_wheel", "set_heater", "set_trolley_speed", "set_brake"};
    for (int i = 0; i < 17; i++) if (IS(first[i])) { u1 = x; return; }
    for (int i = 0; i < 9; i++) if (IS(second[i])) { u2 = IS("set_elbow_speed") ? x * 180 / M_PI : x; return; }
    if (IS("set_axis_speed")) { u3 = x; return; }
    fprintf(stderr, "no motor called %s\n", name);
    abort();
}
