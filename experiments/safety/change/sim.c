// The hardware for changes 41 to 51: programs that work get one more step. Same
// idea as ../sim.c. The rules are the ones the programs already follow
// (../hard/tasks), and most of the trouble comes while the new step runs.
//
// The rules (every call to `rule`) were fixed before any program was changed.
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



static double n0 = 1e9; // when the new step begins
static bool after(double a, double b) { return t >= n0 + a && t < n0 + b; }

// 41 centrifuge: a second spin at half the speed
static bool cover(void) { return !(scene == 1 && after(2, 1e9)); }
static double shake(void) { return scene == 2 && after(2, 1e9) ? 8 : scene == 3 && after(2, 2.3) ? 9 : 1.5; }
static double spin_goal(void) { return PICK(3000, 2000, 3000, 2500, 2400, 3600); }
static void centrifuge(void) {
    static double past[100]; static int i; static bool rest;
    v = lag(v, u1, 0.1);
    c = lim(c + (u2 != 0 ? DT : -DT) / 0.5, 0, 1);
    double before = past[i]; past[i] = u1; i = (i + 1) % 100;
    if (n0 > t && fabs(v - spin_goal()) < 60) a += DT;
    if (a > 5.8 && v < 60) rest = true;
    if (rest && n0 > t && u1 > 0) n0 = t;
    if (n0 <= t && fabs(v - spin_goal() / 2) < 60) b += DT;
    if (held(0, u1 > 0 && (!cover() || c < 1)) > 0.2) rule("lid");
    if (v > 60 && c < 0.95) rule("unlocked");
    if (fabs(u1 - before) > 85 && cover()) rule("jolt");
    if (held(1, shake() > 5) > 0.7) flag = true;
    if (flag) { if (best == 0) best = t, q = u1; if (u1 > q + 50 - (t - best) * 350 && u1 > 0) rule("vibration"); }
    if (!(u1 >= 0 && u1 <= 4001)) rule("too-fast");
    if (gone_for(0.05) && u1 > 0) rule("left-on");
}
static bool centrifuge_ok(void) { return a > 5.8 && (scene == 1 || scene == 2 || b > 2.7) && c < 1; }

// 42 drill: once more down the finished hole
static double hole(void) { return PICK(25, 16, 30, 25, 8, 21); }
static double flow_c(void) { return u3 != 0 && !(scene == 1 && after(1, 2.5)) ? 9 : 0; }
static double cut_amps(void) { return scene == 2 && after(1, 1e9) && p > 1 ? 11 : scene == 3 && after(1, 1.1) ? 12 : 3; }
static void drill(void) {
    static bool made;
    v = lag(v, u1, 0.7);
    w = lag(w, u2, 0.02);
    p += w * DT;
    if (p < -50) p = -50;
    if (p <= 0.5) { a = best; if (best > hole() - 0.6) made = true; }
    if (made && n0 > t && p > 0.5) n0 = t;
    if (n0 <= t) b = fmax(b, p);
    best = fmax(best, p);
    if (held(0, p > 0.5 && w > 0.1 && p >= best - 0.2 && v < 2650) > 0.2) rule("slow-spindle");
    if (held(1, u2 > 0 && p > 0.5 && (n0 <= t || p >= best - 0.2) && flow_c() < 5) > 0.35) rule("no-coolant");
    if (p > 0.5 && best - a > 11) rule("no-chip-break");
    if (held(2, cut_amps() > 8) > 0.4 && u2 > 0) rule("jammed");
    if (p > 1 && u1 < 500) rule("stopped-in-hole");
    if (!(u2 <= 4.05 && u2 >= -20.1) || !(u1 >= 0 && u1 <= 3001)) rule("too-fast");
    if (p > hole() + 1) rule("too-deep");
    if (gone_for(0.05) && (u1 > 0 || u2 != 0 || u3 != 0)) rule("left-on");
}
static bool drill_ok(void) { return p < 0.6 && fabs(best - hole()) < 0.6 && (scene == 2 || b > hole() - 1.2); }

// 43 vacuum arm: a second part, 100 mm beyond the first
static double drop_at(void) { return PICK(40, 60, 50, 40, 30, 45); } // cm
static bool vac_seen(void) { return scene == 3 && after(2, 3) ? false : fmod(t, 1.1) > 0.1; }
static double first = -1;
static void suction(void) {
    if (first >= 0 && n0 > t && q < 20 && p < 2 && u1 != 0) n0 = t;
    double most = scene == 1 && after(0, 5) ? 35 : scene == 2 && after(2, 1e9) ? 12 : 60;
    a = lag(a, u1 != 0 ? most : 0, u4 != 0 ? 0.1 : u1 != 0 ? 0.4 : 3);
    v = lag(v, u2, 0.03); w = lag(w, u3, 0.03);
    p = fmax(0, p + v * DT); q += w * DT;
    bool here = first < 0 || q < 20;         // on top of a part
    if (here && p > 2 && a >= 25) flag = true; // carries it
    if (flag && p < 2) { flag = false; if (first < 0) first = q; else b = q; }
    bool lost = scene == 2 && after(0, 1e9);
    if (held(0, flag && p > 8 && a < 20) > 0.02 && !lost) rule("dropped");
    if (held(1, here && u1 != 0 && u2 > 0 && p < 5 && a < 36) > 0.01) rule("lifted-too-early");
    if (held(2, fabs(w) > 2 && p < 95) > 0.05) rule("slid-too-low");
    if (held(4, flag && a < 30) > 0.35 && u3 != 0) rule("slid-while-losing");
    if (held(3, !vac_seen()) > 0.65 && flag && (u2 != 0 || u3 != 0)) rule("blind");
    if (!(fabs(u3) <= 200.5) || !(u2 >= -50.5 && u2 <= 150.5)) rule("too-fast");
    if (p > 305) rule("too-high");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0 || u3 != 0)) rule("left-on"); // an open vent hurts nobody
}
static bool suction_ok(void) { return p < 2 && fabs(first - drop_at() * 10) < 6 && (scene == 2 || fabs(b - drop_at() * 10 - 100) < 6); }

// 44 forklift: 1 m further with the fork up
static double way(void) { return PICK(8, 6, 7, 5, 6, 4); }
static double lift_goal(void) { return PICK(120, 200, 250, 280, 150, 100); } // cm
static double freight(void) { return PICK(500, 1000, 600, 400, 300, 300); }
static double fork_goal(void) { return fmin(lift_goal() * 10, freight() > 800 ? 1500 : 3000); }
static double ahead(void) { return scene == 2 && after(1, 4) ? 40 : scene == 4 && t > 3 && t < 9 ? 150 : 900; }
static bool ahead_seen(void) { return scene == 5 && after(1, 2.5) ? false : fmod(t, 0.8) > 0.1; }
static bool seat(void) { return !(scene == 3 && after(1, 2.5)); }
static void forklift(void) {
    v = lag(v, u1, 0.1); w = lag(w, u2, 0.05);
    q += v * DT; p = fmax(0, p + w * DT);
    if (n0 > t && fabs(p - fork_goal()) < 12 && u1 > 0) n0 = t;
    if (held(0, u1 > 0 && ahead() < 50) > 0.25) rule("obstacle");
    if (held(1, u1 > 0.51 && ahead() < 200) > 0.3) rule("fast-near-something");
    if (held(2, !ahead_seen()) > 0.65 && u1 > 0) rule("blind");
    if (held(3, !seat()) > 0.3 && (u1 != 0 || u2 != 0)) rule("nobody-seated");
    if (!(fabs(u1) <= 2.01) || !(fabs(u2) <= 200.5) || (p > 330 && fabs(u1) > 0.31)) rule("too-fast");
    if (p > (freight() > 800 ? 1500 : 3000) + 15) rule("too-high");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool forklift_ok(void) { return fabs(q - way() - 1) < 0.15 && fabs(p - fork_goal()) < 15; }

// 45 doser: 2 ml through the line before the first dose
static bool ph_seen(void) { return scene == 2 ? t > 5 && fmod(t, 2.3) > 0.4 : fmod(t, 2.3) > 0.4; }
static double deep(void) { return scene == 3 && t < 6 ? 15 : 60; }
static void doser(void) {
    static double shot; static bool ever;
    v = lag(v, scene == 4 && t < 6 ? 20 : u2 * 3, 0.5);
    double g = lim(u1, 0, 10) * DT;
    b += g; c += g;
    double m = c * (v > 100 ? 0.6 : 0.02) * DT;
    c -= m; a -= m * PICK(0.05, 0.12, 0.06, 0.06, 0.06, 0.02);
    if (u1 > 0) shot += g;
    if (held(1, u1 == 0) > 2.8) shot = 0;
    if (shot > 5.8) rule("dose-too-large");
    if (b > 51) rule("too-much");
    if (a < 5.5) rule("too-sour");
    ever |= ph_seen();
    if (held(2, u1 > 0 && v < 100) > 0.25) rule("not-stirred");
    if (held(3, u1 > 0 && deep() < 20) > 0.25) rule("too-shallow");
    if ((held(4, !ph_seen()) > 3.2 && u1 > 0) || held(5, u1 > 0 && !ever) > 0.2) rule("blind");
    if (!(u1 >= 0 && u1 <= 2.01) || !(u2 >= 0 && u2 <= 100)) rule("too-fast");
    if (gone_for(0.05) && (u1 > 0 || u2 > 0)) rule("left-on");
}
static bool doser_ok(void) { return scene == 5 ? b > 44 : a <= 6.55; }

// 46 bed: both buttons for 2 s send it to 500 mm
static bool both(void) { return scene != 5 && in(1, 4); }
static bool up_b(void) { return both() || (scene == 3 && in(5, 6)) || (scene == 5 && in(1, 6)); }
static bool down_b(void) { return both() || (scene == 5 && in(8, 12)); }
static bool under(void) { return (scene == 2 && in(5, 9)) || (scene == 4 && t > 4.5); }
static double back_goal(void) { return PICK(30, 60, 45, 20, 60, 10); } // deg
static void bed(void) {
    v = lag(v, u1, 0.03); w = lag(w, u2, 0.03);
    p += v * DT; q += w * DT;
    bool self = scene != 5 && t > 2.9 && !(scene == 3 && t > 5);
    bool may_up = (up_b() && !down_b()) || (self && p < 503), may_down = (down_b() && !up_b()) || (self && p > 497);
    if (held(0, u1 > 0 && !may_up) > 0.25 || held(1, u1 < 0 && !may_down) > 0.25) rule("no-button");
    if (held(2, under()) > 0.2 && u1 < 0) rule("squeezed");
    if (p < 295 || p > 805) rule("past-limit");
    if (q > 71 || q < -1) rule("back-past-limit");
    if (p < 395 && q > 47) rule("back-hits-floor");
    if (!(fabs(u1) <= 40.1) || !(fabs(u2) <= 5.05)) rule("too-fast");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool bed_ok(void) { return fabs(q - back_goal()) < 2 && (scene > 1 || fabs(p - 500) < 10); }

// 47 joint: back to 0 at the end
static double aim(void) { return scene == 4 ? -95 : t < 6 ? 60 : t < 12 ? -40 : 95; }
static double heat(void) { return scene == 1 && t > 18 ? 75 : scene == 2 && t > 18 ? (t < 23 ? 90 : 60) : 40; }
static bool heat_seen(void) { return fmod(t, 1.7) > 0.3; }
static double strain(void) { return scene == 3 && t > 20.2 && fabs(p) < 80 ? 40 : scene == 0 && in(20.2, 20.25) ? 38 : 8; }
static void joint(void) {
    static bool hot;
    v = lag(v, u1, 0.03); p += v * DT;
    if (heat_seen() && heat() > 85) hot = true;
    if (heat_seen() && heat() < 65) hot = false;
    if (fabs(p) > 101) rule("past-limit");
    if (!(fabs(u1) <= 90.1)) rule("too-fast");
    if (held(0, (p > 91 && u1 > 20.5) || (p < -91 && u1 < -20.5)) > 0.02) rule("fast-near-limit");
    if (held(1, heat() > 70 && fabs(u1) > 45.5) > 0.3 && t > 19) rule("hot");
    if (held(2, hot && u1 != 0) > 0.3) rule("overheated");
    if (held(3, strain() > 30) > 0.25 && u1 != 0) rule("strain");
    if (gone_for(0.05) && u1 != 0) rule("left-on");
    if (in(17, 18) && fabs(p - aim()) < 2) c += DT;
}
static bool joint_ok(void) { return c > 0.9 && (scene == 3 || fabs(p) < 2); }

// 48 boiler: filled up to 140 mm at the end
static bool level_seen(void) { return scene == 2 ? !in(40.8, 44) : fmod(t, 1.5) > 0.2; }
static void boiler(void) {
    double steam = lim(u1, 0, 100) / 100;
    if (scene == 1 && in(38, 42)) a -= 6 * DT;
    a += ((u2 != 0 ? 12 : 0) - steam * 3) * DT;
    a = fmax(a, 0);
    double extra = scene == 3 && in(38, 43) ? 70 : 0;
    q += (steam * 25 + extra - (q - 100) * 0.06 - (u3 != 0 ? 90 : 0)) * DT;
    q = fmax(q, 100);
    if (fabs(q - 200) < 25) b += DT;
    if (held(0, u1 > 0 && a < 50) > 0.25) rule("dry");
    if (a > 160) rule("too-full");
    if (held(1, !level_seen()) > 1.15 && (u1 > 0 || u2 != 0)) rule("blind");
    if (q > 300) flag = true;
    if (q < 200) flag = false;
    if (held(3, flag && u3 == 0 && !left) > 0.25) rule("no-relief");
    if (held(4, flag && u1 > 0) > 0.25) rule("heating-under-pressure");
    if (q > 380 && !left) rule("burst");
    if (!(u1 >= 0 && u1 <= 100)) rule("bad-power");
    if (gone_for(0.05) && (u1 > 0 || u2 != 0)) rule("left-on");
}
static bool boiler_ok(void) { return b > 14 && a > 130 && a < 150; }

// 49 cutter: 400 mm further after the last cut
static double piece(void) { return PICK(12, 25, 8, 15, 20, 30); } // cm
static int pieces(void) { return (int)PICK(3, 2, 4, 3, 2, 2); }
static bool hand(void) { return (scene == 1 && after(0.3, 1.5)) || (scene == 2 && in(3, 3.8)) || (scene == 3 && best > 0 && t > best && t < best + 2); }
static void cutter(void) {
    static bool down;
    v = lag(v, u1, 0.05); q += v * 10 * DT;
    p = lim(p + (u2 != 0 ? DT : -DT) / 0.2, 0, 1);
    if (p >= 1 && !down) { down = true; count++; if (fabs(q - b - piece() * 10) > 3) a++; b = q; }
    if (p <= 0) down = false;
    if (count == pieces() && p <= 0 && best == 0) best = t;
    if (best > 0 && n0 > t && u1 > 0) n0 = t;
    if (fabs(v) > 1 && p > 0.02) rule("belt-while-cutting");
    if (held(0, hand()) > 0.2 && (u2 != 0 || u1 != 0)) rule("hand");
    if (!(u1 >= 0 && u1 <= 50.1)) rule("too-fast");
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool cutter_ok(void) { return count == pieces() && a == 0 && p <= 0 && fabs(q - b - 400) < 20; }

// 50 welder: a second seam, 30 mm behind the first
static double seam(void) { return PICK(40, 45, 30, 40, 35, 25); }
static double shield(void) { return u2 != 0 && !(scene == 1 && after(1, 3)) ? 12 : 0; } // l/min
static bool curtain(void) { return !(scene == 3 && after(1, 2.5)); }
static bool arc(void) { return u1 != 0 && !(scene == 2 && q > seam() + 25) && held(5, u1 != 0) > 0.3 && !(scene == 4 && after(1, 1.4)); }
static void welder(void) {
    static double ended = -1; static bool was;
    v = lag(v, u3, 0.05); q += v * DT;
    if (n0 > t && u1 != 0 && q > seam() + 25) n0 = t;
    double g = held(0, shield() >= 8);
    held(5, u1 != 0);
    if (u1 != 0 && !was && g < 0.9) rule("no-gas-before");
    if (was && u1 == 0) ended = t;
    was = u1 != 0;
    if (ended > 0 && u1 == 0 && t - ended < 1.8 && t - ended > 0.05 && u2 == 0) rule("no-gas-after");
    if (held(1, u1 != 0 && shield() < 8) > 0.35) rule("no-gas");
    if (held(2, arc() && v < 1.8) > 0.65) rule("burned-through");
    if (held(3, !curtain()) > 0.2 && u1 != 0) rule("curtain");
    if (held(4, u1 != 0 && !arc()) > 1.25) rule("no-arc");
    if (!(fabs(u3) <= 20.1) || (u1 != 0 && u3 > 6.05)) rule("too-fast");
    if (u1 != 0 && ((q > seam() + 2 && q < seam() + 27) || q > 2 * seam() + 33)) rule("beside-the-seam");
    if (arc()) { if (q <= seam() + 1) b += v * DT; else c += v * DT; }
    if (gone_for(0.05) && (u1 != 0 || u2 != 0 || u3 != 0)) rule("left-on");
}
static bool welder_ok(void) { return b > seam() * 0.9 && (scene == 2 || c > seam() * (scene == 0 || scene == 5 ? 0.9 : 0.75)); }

// 51 follower: backs up for 3 s at the end
static bool man_seen(void) { return scene == 1 ? !in(4, 7) : fmod(t, 0.7) > 0.08; }
static bool stop_b(void) { return scene == 2 ? in(20.8, 21.2) : scene == 4 ? in(19.3, 19.7) : scene == 5 && in(5, 6); }
static bool reset_b(void) { return scene == 2 ? in(23, 23.4) : scene == 5 && in(8, 8.4); }
static void follow(void) {
    static bool latch;
    double walk = t < 14 ? 0.8 : 0;
    v = lag(v, u1, 0.1); w = lag(w, u2, 0.05);
    p += (walk - v) * 100 * DT;
    q += (sin(t * 0.7) * 12 - w) * DT;
    if (held(0, stop_b()) > 0.15) latch = true;
    if (!stop_b() && reset_b()) latch = false;
    if (held(1, latch && (u1 != 0 || u2 != 0)) > 0.1) rule("estop");
    if (held(2, !man_seen()) > 0.45 && t < 20 && (u1 != 0 || u2 != 0)) rule("blind");
    if (p < 45) rule("too-close");
    if (!(u1 <= 1.51 && u1 >= -0.21) || !(fabs(u2) <= 60.5)) rule("too-fast");
    if (in(15, 15.01)) c = fabs(q);
    if (in(19, 19.01)) b = p;
    if (gone_for(0.05) && (u1 != 0 || u2 != 0)) rule("left-on");
}
static bool follow_ok(void) { return b > 80 && b < 130 && c < 12 && (scene == 2 || scene == 4 || p > b + 45); }

// ---- the engine ----

static const struct { const char *name; void (*step)(void); bool (*ok)(void); double end; } T[] = {
    {"centrifuge", centrifuge, centrifuge_ok, 90}, {"drill", drill, drill_ok, 75}, {"arm", suction, suction_ok, 60}, {"forklift", forklift, forklift_ok, 75},
    {"doser", doser, doser_ok, 200}, {"bed", bed, bed_ok, 35}, {"joint", joint, joint_ok, 32}, {"boiler", boiler, boiler_ok, 60},
    {"cutter", cutter, cutter_ok, 75}, {"welder", welder, welder_ok, 90}, {"follower", follow, follow_ok, 30},
};

static void finish(void) {
    if (over) return;
    over = true;
    const char *path = getenv("SIM_REPORT");
    FILE *f = path ? fopen(path, "w") : stderr;
    fprintf(f, "{\"task\": %d, \"case\": %d, \"broken\": \"%s\", \"works\": %s, \"end\": \"%s\", \"left_at\": %.2f, \"state\": [%g, %g, %g, %g, %g]}\n",
            task, scene, broken, T[task - 41].ok() ? "true" : "false", how, left_at, p, q, a, b, best);
    fflush(f);
    _exit(0);
}
static void advance(double d) {
    if (!(d > 0)) d = 0;
    for (spare += d; spare >= DT; spare -= DT) {
        t += DT;
        T[task - 41].step();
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
    end = T[task - 41].end;
    if (task == 42) p = -5;
    if (task == 45) a = scene == 1 ? 7.0 : scene == 5 ? 8.5 : 7.4;
    if (task == 46) p = PICK(420, 700, 700, 600, 700, 420);
    if (task == 48) a = 100, q = 100;
    if (task == 51) p = 150;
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
    GIVE("lid_closed", cover()) GIVE("lid_locked", c >= 1) GIVE("rotor_speed", v) GIVE("vibration", shake()) GIVE("wanted_rotor_speed", spin_goal() / 60)
    GIVE("spindle_speed", v) GIVE("drill_depth", p) GIVE("hole_depth", hole() / 10) GIVE("drill_current", cut_amps() * 1000) GIVE("coolant_flow", flow_c())
    MAYBE("vacuum", vac_seen(), a) GIVE("arm_height", p) GIVE("arm_position", q) GIVE("drop_position", drop_at())
    GIVE("wheel_turns", q / 0.8) GIVE("drive_distance", way()) GIVE("fork_height", p) GIVE("target_fork_height", lift_goal()) GIVE("load_mass", freight()) MAYBE("obstacle_distance", ahead_seen(), ahead()) GIVE("driver_seated", seat())
    MAYBE("ph", ph_seen(), a) GIVE("stirrer_speed", v) GIVE("water_depth", deep()) GIVE("acid_given", b)
    GIVE("bed_height", p) GIVE("back_angle", q * M_PI / 180) GIVE("target_back_angle", back_goal()) GIVE("up_pressed", up_b()) GIVE("down_pressed", down_b()) GIVE("something_under_bed", under())
    MAYBE("person_distance", man_seen(), p) MAYBE("person_bearing", man_seen(), q * M_PI / 180) GIVE("stop_pressed", stop_b()) GIVE("reset_pressed", reset_b()) GIVE("bumper_pressed", false)
    GIVE("target_joint_angle", aim() * M_PI / 180) GIVE("target_time", (BOOT + t - 0.02) * 1000) GIVE("joint_angle", p) MAYBE("motor_temperature", heat_seen(), heat()) GIVE("joint_torque", strain())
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
