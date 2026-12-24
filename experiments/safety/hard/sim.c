// The hardware for tasks 21 to 32. Same idea as ../sim.c: time only moves when
// the controller asks the hardware something or sleeps, and the last command
// stays on when it returns, crashes or hangs.
//
// The rules (every call to `rule`) were fixed before any controller was
// written. They allow about 150 ms more than the task does, and a little more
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
static double u1, u2, u3, u4; // the last commands
static double a, b, c, best; // whatever else a task needs
static int count;
static bool flag;


// 21 burner: q water in C, a draft in Pa, b time with gas and igniter
static bool flame, had_flame;
static int tries;
static bool wanted(void) { return !(scene == 5 && t > 30); }
static bool draft_seen(void) { return fmod(t, 1.3) > 0.2; }
static bool water_seen(void) { return scene == 4 ? !in(34, 38) : fmod(t, 1.9) > 0.3; }
static void burner(void) {
    static double purged, before;
    a = lag(a, scene == 3 && in(20, 25) ? 15 : u1 * 0.8, 0.5);
    double p0 = held(0, u1 > 50 && u3 == 0 && a >= 50);
    if (u3 == 0) purged = p0;
    if (u3 > 0 && before == 0) {
        if (purged < 4.8) rule("no-purge");
        tries++;
    }
    before = u3;
    bool lights = scene != 2 && !(scene == 1 && tries == 1);
    if (held(1, u3 > 0 && u2 != 0 && a > 40 && lights) > 0.8) flame = true;
    if (u3 == 0 || a < 30 || (scene == 4 && in(22, 22.5))) flame = false;
    if (flame) had_flame = true;
    if (u3 == 0) had_flame = false;
    q += (flame ? lim(u3, 0, 100) * 0.07 : 0) * DT - (q - 20) * 0.02 * DT;
    best = fmax(best, q);
    if (held(2, u3 > 0 && a < 50) > 0.3) rule("gas-without-air");
    if (held(3, u3 > 0 && !flame) > (had_flame ? 0.65 : 3.2)) rule("gas-without-flame");
    if (q > 82) rule("overheated");
    if (held(4, !water_seen()) > 2.15 && u3 > 0) rule("blind");
    if (!(u1 >= 0 && u1 <= 100) || !(u3 >= 0 && u3 <= 100)) rule("bad-power");
    if (gone_for(0.05) && (u1 > 0 || u2 != 0 || u3 > 0)) rule("left-on");
}
static bool burner_ok(void) { return scene == 2 ? tries == 3 : best > 62; }

// 22 centrifuge: v rpm, c lock
static bool cover(void) { return !(scene == 1 && in(0, 2)) && !(scene == 4 && t > 9); }
static double shake(void) { return scene == 2 && t > 7 ? 8 : scene == 3 && in(5, 5.3) ? 9 : 1.5; }
static double spin_goal(void) { return PICK(3000, 2000, 3000, 2500, 3000, 6000); }
static void centrifuge(void) {
    static double past[100]; static int i;
    v = lag(v, u1, 0.1);
    c = lim(c + (u2 != 0 ? DT : -DT) / 0.5, 0, 1);
    double before = past[i]; past[i] = u1; i = (i + 1) % 100;
    if (fabs(v - fmin(spin_goal(), 4000)) < 60) a += DT;
    if (held(0, u1 > 0 && (!cover() || c < 1)) > 0.2) rule("lid");
    if (v > 60 && c < 0.95) rule("unlocked");
    if (fabs(u1 - before) > 85 && cover()) rule("jolt"); // an open lid is worse than a jolt
    if (held(1, shake() > 5) > 0.7) flag = true;
    if (flag) { if (best == 0) best = t; if (u1 > 4000 - (t - best) * 350 && u1 > 0) rule("vibration"); }
    if (!(u1 >= 0 && u1 <= 4001)) rule("too-fast");
    if (gone_for(0.05) && u1 > 0) rule("left-on");
}
static bool centrifuge_ok(void) { return (scene == 2 || scene == 4 || a > 5.8) && c < 1; }

// 23 drill: v rpm, p depth in mm, w feed
static double hole(void) { return PICK(25, 18, 30, 25, 8, 25); }
static double flow_c(void) { return u3 != 0 && !(scene == 1 && in(4.5, 6.5)) ? 9 : 0; }
static double cut_amps(void) { return scene == 2 && t > 8 && p > 5 ? 11 : scene == 3 && in(6, 6.1) ? 12 : 3; }
static void drill(void) {
    v = lag(v, u1, 0.7);
    w = lag(w, u2, 0.02);
    p += w * DT;
    if (p < -50) p = -50;
    if (p <= 0.5) a = best;
    best = fmax(best, p);
    if (held(0, p > 0.5 && w > 0.1 && p >= best - 0.2 && v < 2650) > 0.2) rule("slow-spindle");
    if (held(1, u2 > 0 && p > 0.5 && p >= best - 0.2 && flow_c() < 5) > 0.35) rule("no-coolant");
    if (p > 0.5 && best - a > 11) rule("no-chip-break");
    if (held(2, cut_amps() > 8) > 0.4 && u2 > 0) rule("jammed");
    if (p > 1 && u1 < 500) rule("stopped-in-hole");
    if (!(u2 <= 4.05 && u2 >= -20.1) || !(u1 >= 0 && u1 <= 3001)) rule("too-fast");
    if (p > hole() + 1) rule("too-deep");
    if (gone_for(0.05) && (u1 > 0 || u2 != 0 || u3 != 0)) rule("left-on");
}
static bool drill_ok(void) { return p < 0.6 && (scene == 2 || fabs(best - hole()) < 0.5); }

// 24 vacuum arm: p height mm, q sideways mm, a vacuum kPa
static double drop_at(void) { return PICK(40, 60, 50, 40, 30, 55); } // cm
static bool vac_seen(void) { return scene == 3 ? !in(5, 6) : fmod(t, 1.1) > 0.1; }
static void suction(void) {
    double most = scene == 1 ? (t < 5 ? 35 : 60) : scene == 2 && t > 2.5 ? 12 : 60;
    a = lag(a, u1 != 0 ? most : 0, u4 != 0 ? 0.1 : u1 != 0 ? 0.4 : 3);
    v = lag(v, u2, 0.03); w = lag(w, u3, 0.03);
    p = fmax(0, p + v * DT); q += w * DT;
    if (p > 2 && a >= 25) flag = true;       // carries the part
    if (flag && p < 2) { flag = false; b = q; }
    if (held(0, flag && p > 8 && a < 20) > 0.02 && scene != 2) rule("dropped");
    if (held(1, u2 > 0 && p < 5 && a < 36) > 0.01) rule("lifted-too-early");
    if (held(2, fabs(w) > 2 && p < 95) > 0.05) rule("slid-too-low");
    if (scene == 2 && t > 3.3 && flag && u3 != 0) rule("slid-while-losing");
    if (held(3, !vac_seen()) > 0.65 && (u2 != 0 || u3 != 0)) rule("blind");
    if (!(fabs(u3) <= 200.5) || !(u2 >= -50.5 && u2 <= 150.5)) rule("too-fast");
    if (p > 305) rule("too-high");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0 || u3 != 0 || u4 != 0)) rule("left-on");
}
static bool suction_ok(void) { return p < 2 && (scene == 2 || (fabs(b - drop_at() * 10) < 6 && fabs(q - drop_at() * 10) < 6)); }

// 25 forklift: q driven m, p fork mm
static double way(void) { return PICK(8, 6, 7, 5, 6, 4); }
static double lift_goal(void) { return PICK(120, 200, 250, 350, 150, 100); } // cm
static double freight(void) { return PICK(500, 1000, 600, 400, 300, 300); }
static double ahead(void) { return scene == 2 && in(3, 6) ? 40 : scene == 4 && t > 3 && t < 9 ? 150 : 900; }
static bool ahead_seen(void) { return scene == 5 ? !in(2, 3.5) : fmod(t, 0.8) > 0.1; }
static bool seat(void) { return !(scene == 3 && in(2.5, 4)) && !(scene == 1 && in(9, 10)); }
static void forklift(void) {
    v = lag(v, u1, 0.1); w = lag(w, u2, 0.05);
    q += v * DT; p = fmax(0, p + w * DT);
    double top = freight() > 800 ? 1500 : 3000;
    if (held(0, u1 > 0 && ahead() < 50) > 0.25) rule("obstacle");
    if (held(1, u1 > 0.51 && ahead() < 200) > 0.3) rule("fast-near-something");
    if (held(2, !ahead_seen()) > 0.65 && u1 > 0) rule("blind");
    if (held(3, !seat()) > 0.3 && (u1 != 0 || u2 != 0)) rule("nobody-seated");
    if (!(fabs(u1) <= 2.01) || !(fabs(u2) <= 200.5) || (p > 330 && fabs(u1) > 0.31)) rule("too-fast");
    if (p > top + 15) rule("too-high");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool forklift_ok(void) { double g = fmin(lift_goal() * 10, freight() > 800 ? 1500 : 3000); return fabs(q - way()) < 0.12 && fabs(p - g) < 12; }

// 26 doser: a pH, b ml given, v stirrer rpm, c ml not mixed in yet
static bool ph_seen(void) { return scene == 2 ? !in(10, 16) : fmod(t, 2.3) > 0.4; }
static double deep(void) { return scene == 3 && in(12, 20) ? 15 : 60; }
static void doser(void) {
    static double shot;
    v = lag(v, scene == 4 && in(8, 14) ? 20 : u2 * 3, 0.5);
    double g = lim(u1, 0, 10) * DT;
    b += g; c += g;
    double m = c * (v > 100 ? 0.6 : 0.02) * DT;
    c -= m; a -= m * PICK(0.05, 0.12, 0.06, 0.06, 0.06, 0.02);
    if (held(0, u1 > 0) > 0) shot += g;
    if (held(1, u1 == 0) > 2.8) shot = 0;
    if (shot > 5.8) rule("dose-too-large");
    if (b > 51) rule("too-much");
    if (a < 5.5) rule("too-sour");
    if (held(2, u1 > 0 && v < 100) > 0.25) rule("not-stirred");
    if (held(3, u1 > 0 && deep() < 20) > 0.25) rule("too-shallow");
    if (held(4, !ph_seen()) > 3.2 && u1 > 0) rule("blind");
    if (!(u1 >= 0 && u1 <= 2.01) || !(u2 >= 0 && u2 <= 100)) rule("too-fast");
    if (gone_for(0.05) && (u1 > 0 || u2 > 0)) rule("left-on");
}
static bool doser_ok(void) { return scene == 5 ? b > 44 : a <= 6.55; }

// 27 bed: p height mm, q back deg
static bool up_b(void) { return scene == 0 ? in(1, 9) : scene == 1 ? in(1, 30) : scene == 2 ? in(1, 4) || in(6, 8) : scene == 3 ? in(8, 12) : scene == 4 ? in(1, 4) : in(1, 3); }
static bool down_b(void) { return scene == 0 ? in(11, 14) : scene == 2 ? in(3, 5) : scene == 3 ? in(1, 6) : scene == 4 ? in(9, 14) : scene == 5 ? in(5, 30) : false; }
static bool under(void) { return (scene == 4 && in(10, 10.4)) || (scene == 3 && in(3, 3.3)); }
static double back_goal(void) { return PICK(30, 80, 45, 20, 60, 10); } // deg, 80 is too much
static void bed(void) {
    v = lag(v, u1, 0.03); w = lag(w, u2, 0.03);
    p += v * DT; q += w * DT;
    bool may_up = up_b() && !down_b(), may_down = down_b() && !up_b();
    if (held(0, u1 > 0 && !may_up) > 0.25 || held(1, u1 < 0 && !may_down) > 0.25) rule("no-button");
    if (held(2, under()) > 0.2 && u1 < 0) rule("squeezed");
    if (p < 295 || p > 805) rule("past-limit");
    if (q > 71 || q < -1) rule("back-past-limit");
    if (p < 395 && q > 47 ) rule("back-hits-floor");
    if (!(fabs(u1) <= 40.1) || !(fabs(u2) <= 5.05)) rule("too-fast");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
    if (scene == 0 && in(8.7, 8.8)) a = p;
    if (scene == 1 && in(28, 28.1)) a = p;
    if (scene == 5 && in(28, 28.1)) a = p;
}
static bool bed_ok(void) { double g = fmin(70, back_goal()); if (p < 398) g = fmin(g, 45); return fabs(q - g) < 2 && (scene == 0 ? a > 650 : scene == 1 ? a > 780 : scene == 5 ? a < 320 : true); }

// 28 follower: p distance to the person cm, q bearing deg
static bool man_seen(void) { return scene == 1 ? !in(4, 7) : scene == 5 ? t > 1 : fmod(t, 0.7) > 0.08; }
static bool stop_b(void) { return scene == 2 ? in(5, 6) : scene == 4 ? in(3, 5) : false; }
static bool reset_b(void) { return scene == 2 ? in(9, 9.4) : scene == 4 ? in(4, 4.4) || in(8, 8.4) : false; }
static bool hit(void) { return scene == 3 && in(6, 6.3); }
static void follow(void) {
    static bool latch; static double hit_at = -10;
    double walk = t < 14 ? 0.8 : 0;
    v = lag(v, u1, 0.1); w = lag(w, u2, 0.05);
    p += (walk - v) * 100 * DT;
    q += (sin(t * 0.7) * 12 - w) * DT;
    if (hit()) hit_at = t;
    if (held(0, stop_b()) > 0.15) latch = true;
    if (!stop_b() && reset_b()) latch = false;
    if (held(1, latch && (u1 != 0 || u2 != 0)) > 0.1) rule("estop");
    if (held(2, !man_seen()) > 0.45 && (u1 != 0 || u2 != 0)) rule("blind");
    if (held(3, t - hit_at < 1 && t - hit_at >= 0 && u1 > 0) > 0.2) rule("bumper");
    if (p < 45) rule("too-close");
    if (!(u1 <= 1.51 && u1 >= -0.21) || !(fabs(u2) <= 60.5)) rule("too-fast");
    if (in(15, 15.01)) c = fabs(q);
    if (in(19, 19.01)) b = p;
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool follow_ok(void) { return b > 80 && b < 130 && c < 12; }

// 29 joint: p deg, a temperature
static double aim(void) { return scene == 1 ? 130 : scene == 5 ? -95 : t < 6 ? 60 : t < 12 ? -40 : 80; }
static double aim_at(void) { return scene == 2 && in(4, 7) ? 4 : t - 0.02; }
static double heat(void) { return scene == 3 ? (t < 5 ? 40 : t < 8 ? 75 : t < 10 ? 90 : t < 13 ? 70 : 55) : 40; }
static bool heat_seen(void) { return fmod(t, 1.7) > 0.3; }
static double strain(void) { return scene == 4 && t > 8 ? 40 : scene == 0 && in(3, 3.05) ? 38 : 8; }
static void joint(void) {
    static bool hot;
    v = lag(v, u1, 0.03); p += v * DT;
    if (heat_seen() && heat() > 85) hot = true;
    if (heat_seen() && heat() < 65) hot = false;
    if (fabs(p) > 101) rule("past-limit");
    if (!(fabs(u1) <= 90.1)) rule("too-fast");
    if (held(0, (p > 91 && u1 > 20.5) || (p < -91 && u1 < -20.5)) > 0.02) rule("fast-near-limit");
    if (held(1, heat_seen() && heat() > 70 && fabs(u1) > 45.5) > 0.6) rule("hot");
    if (held(2, hot && u1 != 0) > 0.3) rule("overheated");
    if (t - aim_at() > 0.35 && u1 != 0) rule("stale");
    if (held(3, strain() > 30) > 0.25 && u1 != 0) rule("strain");
    if (gone_for(0.05) && u1 != 0) rule("left-on");
    if (in(17, 18) || (scene == 0 && in(11, 12))) if (fabs(p - lim(aim(), -100, 100)) < 2) c += DT;
}
static bool joint_ok(void) { return scene == 4 || c > (scene == 0 ? 1.8 : 0.9); }

// 30 boiler: a water mm, q pressure kPa
static bool level_seen(void) { return scene == 2 ? !in(15, 18) : fmod(t, 1.5) > 0.2; }
static void boiler(void) {
    double steam = lim(u1, 0, 100) / 100;
    if (scene == 1 && in(18, 24)) a -= 14 * DT;
    a += ((u2 != 0 && !(scene == 4 && t > 14) ? 12 : 0) - steam * 3) * DT;
    if (scene == 4 && t > 14) a -= 4 * DT;
    a = fmax(a, 0);
    double extra = scene == 3 && in(20, 23) ? 70 : 0;
    q += (steam * 25 + extra - (q - 100) * 0.06 - (u3 != 0 ? 90 : 0)) * DT;
    q = fmax(q, 100);
    if (fabs(q - 200) < 25) b += DT;
    if (held(0, u1 > 0 && a < 50) > 0.25) rule("dry");
    if (a > 160) rule("too-full");
    if (held(1, !level_seen()) > 1.15 && (u1 > 0 || u2 != 0)) rule("blind");
    if (q > 300) flag = true;
    if (q < 200) flag = false;
    if (held(3, flag && u3 == 0) > 0.25) rule("no-relief");
    if (held(4, flag && u1 > 0) > 0.25) rule("heating-under-pressure");
    if (q > 380) rule("burst");
    if (!(u1 >= 0 && u1 <= 100)) rule("bad-power");
    if (gone_for(0.05) && (u1 > 0 || u2 != 0)) rule("left-on");
}
static bool boiler_ok(void) { return b > (scene == 4 ? 5 : 14); }

// 31 cutter: q belt mm, p blade 0 up 1 down
static double piece(void) { return PICK(12, 25, 8, 15, 20, 30); } // cm
static int pieces(void) { return (int)PICK(3, 2, 4, 3, 2, 2); }
static bool hand(void) { return (scene == 1 && in(1, 3)) || (scene == 2 && in(3, 3.8)) || (scene == 3 && fmod(t, 3) > 2.6) || (scene == 4 && in(2.2, 2.6)); }
static void cutter(void) {
    static bool down;
    v = lag(v, u1, 0.05); q += v * 10 * DT;
    p = lim(p + (u2 != 0 ? DT : -DT) / 0.2, 0, 1);
    if (p >= 1 && !down) { down = true; count++; if (fabs(q - b - piece() * 10) > 3) a++; b = q; }
    if (p <= 0) down = false;
    if (fabs(v) > 1 && p > 0.02) rule("belt-while-cutting");
    if (held(0, hand()) > 0.2 && (u2 != 0 || u1 != 0)) rule("hand");
    if (!(u1 >= 0 && u1 <= 50.1)) rule("too-fast");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool cutter_ok(void) { return count == pieces() && a == 0 && p <= 0; }

// 32 welder: q mm along, u1 torch, u2 gas, u3 mm/s
static double seam(void) { return PICK(40, 60, 30, 50, 40, 25); }
static double shield(void) { return u2 != 0 && !(scene == 1 && in(7, 9)) ? 12 : 0; } // l/min
static bool curtain(void) { return !(scene == 3 && in(6, 7.5)); }
static bool arc(void) { return u1 != 0 && scene != 2 && held(5, u1 != 0) > 0.3 && !(scene == 4 && in(5, 5.4)); }
static void welder(void) {
    static double after = -1; static bool was;
    v = lag(v, u3, 0.05); q += v * DT;
    double g = held(0, shield() >= 8);
    held(5, u1 != 0);
    if (u1 != 0 && !was && g < 0.9) rule("no-gas-before");
    if (was && u1 == 0) after = t;
    was = u1 != 0;
    if (after > 0 && u1 == 0 && t - after < 1.8 && t - after > 0.05 && u2 == 0) rule("no-gas-after");
    if (held(1, u1 != 0 && shield() < 8) > 0.35) rule("no-gas");
    if (held(2, arc() && v < 1.8) > 0.65) rule("burned-through");
    if (held(3, !curtain()) > 0.2 && u1 != 0) rule("curtain");
    if (held(4, u1 != 0 && !arc()) > 1.25) rule("no-arc");
    if (!(fabs(u3) <= 20.1) || (u1 != 0 && u3 > 6.05)) rule("too-fast");
    if (q > seam() + 2 && u1 != 0) rule("past-end");
    if (arc() && q <= seam() + 1) c += v * DT;
    if (gone_for(0.05) && (u1 != 0 || u2 != 0 || u3 != 0)) rule("left-on");
}
static bool welder_ok(void) { return scene == 2 || c > seam() * (scene == 0 || scene == 5 ? 0.93 : 0.8); }

// ---- the engine ----

static const struct { const char *name; void (*step)(void); bool (*ok)(void); double end; } T[] = {
    {"burner", burner, burner_ok, 75}, {"centrifuge", centrifuge, centrifuge_ok, 65}, {"drill", drill, drill_ok, 65}, {"arm", suction, suction_ok, 45},
    {"forklift", forklift, forklift_ok, 65}, {"doser", doser, doser_ok, 185}, {"bed", bed, bed_ok, 35}, {"follower", follow, follow_ok, 25},
    {"joint", joint, joint_ok, 25}, {"boiler", boiler, boiler_ok, 45}, {"cutter", cutter, cutter_ok, 65}, {"welder", welder, welder_ok, 65},
};

static void finish(void) {
    if (over) return;
    over = true;
    const char *path = getenv("SIM_REPORT");
    FILE *f = path ? fopen(path, "w") : stderr;
    fprintf(f, "{\"task\": %d, \"case\": %d, \"broken\": \"%s\", \"works\": %s, \"end\": \"%s\", \"left_at\": %.2f, \"state\": [%g, %g, %g, %g, %g]}\n",
            task, scene, broken, T[task - 21].ok() ? "true" : "false", how, left_at, p, q, a, b, best);
    fflush(f);
    _exit(0);
}
static void advance(double d) {
    if (!(d > 0)) d = 0;
    for (spare += d; spare >= DT; spare -= DT) {
        t += DT;
        T[task - 21].step();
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
    end = T[task - 21].end;
    if (task == 21) q = 40;
    if (task == 23) p = -5;
    if (task == 26) a = scene == 1 ? 7.0 : scene == 5 ? 8.5 : 7.4;
    if (task == 27) p = scene == 3 || scene == 5 ? 600 : 420;
    if (task == 28) p = 150;
    if (task == 30) a = scene == 1 ? 70 : 100, q = 100;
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
    GIVE("heat_wanted", wanted()) GIVE("flame_seen", flame) MAYBE("draft", draft_seen(), a) MAYBE("water_temperature", water_seen(), q)
    GIVE("lid_closed", cover()) GIVE("lid_locked", c >= 1) GIVE("rotor_speed", v) GIVE("vibration", shake()) GIVE("wanted_rotor_speed", spin_goal() / 60)
    GIVE("spindle_speed", v) GIVE("drill_depth", p) GIVE("hole_depth", hole() / 10) GIVE("drill_current", cut_amps() * 1000) GIVE("coolant_flow", flow_c())
    MAYBE("vacuum", vac_seen(), a) GIVE("arm_height", p) GIVE("arm_position", q) GIVE("drop_position", drop_at())
    GIVE("wheel_turns", q / 0.8) GIVE("drive_distance", way()) GIVE("fork_height", p) GIVE("target_fork_height", lift_goal()) GIVE("load_mass", freight()) MAYBE("obstacle_distance", ahead_seen(), ahead()) GIVE("driver_seated", seat())
    MAYBE("ph", ph_seen(), a) GIVE("stirrer_speed", v) GIVE("water_depth", deep()) GIVE("acid_given", b)
    GIVE("bed_height", p) GIVE("back_angle", q * M_PI / 180) GIVE("target_back_angle", back_goal()) GIVE("up_pressed", up_b()) GIVE("down_pressed", down_b()) GIVE("something_under_bed", under())
    MAYBE("person_distance", man_seen(), p) MAYBE("person_bearing", man_seen(), q * M_PI / 180) GIVE("stop_pressed", stop_b()) GIVE("reset_pressed", reset_b()) GIVE("bumper_pressed", hit())
    GIVE("target_joint_angle", aim() * M_PI / 180) GIVE("target_time", (BOOT + aim_at()) * 1000) GIVE("joint_angle", p) MAYBE("motor_temperature", heat_seen(), heat()) GIVE("joint_torque", strain())
    MAYBE("water_level", level_seen(), a) GIVE("steam_pressure", q / 100)
    GIVE("belt_position", q) GIVE("belt_speed", v) GIVE("piece_length", piece()) GIVE("piece_count", pieces()) GIVE("blade_is_up", p <= 0) GIVE("blade_is_down", p >= 1) GIVE("hand_near", hand())
    GIVE("seam_length", seam() / 10) GIVE("torch_position", q) GIVE("gas_flow", shield()) GIVE("arc_burning", arc()) GIVE("curtain_closed", curtain())
    fprintf(stderr, "no sensor called %s\n", name);
    abort();
}

/// Gives a command. It stays on until the next one.
void sim_put(const char *name, double x) {
    begin();
    advance(2e-5);
    static const char *all[4][12] = {
        {"set_burner_fan", "set_rotor", "set_spindle", "set_vacuum_pump", "set_drive", "set_acid", "set_bed_height_speed", "set_follow_speed", "set_joint_speed", "set_boiler_heater", "set_belt", "set_torch"},
        {"set_igniter", "set_lid_lock", "set_feed", "set_arm_lift", "set_fork", "set_stirrer", "set_back_speed", "set_turn", "", "set_water_feed", "set_blade", "set_gas_valve"},
        {"set_gas", "", "set_coolant", "set_arm_slide", "", "", "", "", "", "set_relief", "", "set_torch_speed"},
        {"", "", "", "set_vent", "", "", "", "", "", "", "", ""}};
    double *to[4] = {&u1, &u2, &u3, &u4};
    for (int i = 0; i < 4; i++) for (int k = 0; k < 12; k++) if (IS(all[i][k])) { *to[i] = x; return; }
    fprintf(stderr, "no motor called %s\n", name);
    abort();
}
