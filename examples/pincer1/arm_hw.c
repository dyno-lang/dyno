// The C side of arm.dy: the four joints of Pincer1's arm, reached through the
// rosbridge websocket that runs on the robot.
//
// A servo takes a position and a time to get there. Dyno sends a speed for each
// joint, and a thread here turns the speeds into the next positions ten times a
// second, so stopping means that a servo stays where it is. Where the servos
// really are gets asked of the board that drives them, all four in one
// question, and the sensor functions give each answer once.
//
// With PINCER_LOOK_ONLY set, nothing is ever sent to a servo: the readings work
// and the motors do nothing.
#include <math.h>
#include <stdatomic.h>
#include <time.h>

#include "rosbridge.h"

#define JOINTS 4
#define PER_RAD 238.732     // counts in a radian: a thousand over 240 degrees
#define BEAT 0.1            // seconds from one small move to the next
#define STEP 30.0           // counts a joint may be sent in one beat, whatever Dyno says
#define HELD 30.0           // counts: stopped this far from where it was sent, something holds it, and it is told to stay

// pan, shoulder, elbow, tilt
static const int ID[JOINTS] = {19, 20, 21, 22};
static const double REST[JOINTS] = {500, 500, 125, 600};    // counts where the arm stands with the camera up
static const double LOW[JOINTS] = {370, 440, 110, 520};     // counts a joint is never sent past, whatever Dyno says
static const double HIGH[JOINTS] = {630, 560, 215, 680};
static const char *NAME[JOINTS] = {"pan", "shoulder", "elbow", "tilt"};

static pthread_mutex_t stepping = PTHREAD_MUTEX_INITIALIZER;
static _Atomic double speed[JOINTS];                    // rad/s, what Dyno sent last
static _Atomic double real_at[JOINTS], behind_by[JOINTS]; // counts
static _Atomic double target[JOINTS], sent_to[JOINTS];  // counts: where it is going, and where it was told to go last
static _Atomic bool seen[JOINTS];                       // the board's last answer had this servo in it
static _Atomic double read_at;                          // when the board last said where the servos are
static _Atomic double asked_sent[JOINTS];               // where each had been sent when the board was asked last
static _Atomic int reading, lag;                        // count up with every answer of the board
static int given_angle[JOINTS], given_lag[JOINTS];
static _Atomic bool lost;
static bool started, quiet, look_only;
static FILE *trace;                                     // PINCER_TRACE=file: a line for every beat and every answer
static _Atomic double asked_at;

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec * 1e-9;
}

// The board's answer has one row for each servo that was asked about, in the
// order of the question, and in a row `"position": [508]`, or `[]` when the
// servo said nothing.
static bool places_in(const char *text, double at[JOINTS], bool has[JOINTS]) {
    const char *p = text;
    for (int j = 0; j < JOINTS; j++) {
        p = strstr(p, "\"position\"");
        if (!p) return false;
        p = strchr(p, '[');
        if (!p) return false;
        char *end;
        at[j] = strtod(p + 1, &end);
        has[j] = end != p + 1;
        p++;
    }
    return true;
}

static void ask(int n) {
    char text[400];
    int k = snprintf(text, sizeof text, "{\"op\":\"call_service\",\"service\":\"/ros_robot_controller/bus_servo/get_state\",\"args\":{\"cmd\":[");
    for (int j = 0; j < JOINTS; j++) k += snprintf(text + k, sizeof text - (size_t)k, "%s{\"id\":%d,\"get_position\":1}", j ? "," : "", ID[j]);
    snprintf(text + k, sizeof text - (size_t)k, "]},\"id\":\"dyno%d\"}", n);
    asked_at = now();
    for (int j = 0; j < JOINTS; j++) asked_sent[j] = sent_to[j];
    if (!say(text)) lost = true;
}

static void *listen_to_it(void *arg) {
    for (;;) {
        char *text = hear();
        if (!text) {
            lost = true;
            return arg;
        }
        double at[JOINTS];
        bool has[JOINTS];
        if (strstr(text, "service_response") && strstr(text, "\"dyno") && places_in(text, at, has)) {
            for (int j = 0; j < JOINTS; j++) {
                if (has[j]) real_at[j] = at[j];
                seen[j] = has[j];
            }
            read_at = now();
            reading++;
            // How far behind they are: against where they had been sent when
            // the question went out. Against where they are sent now, an
            // answer that took long makes a servo that moves look held.
            if (!strstr(text, "\"dyno0\"")) {
                for (int j = 0; j < JOINTS; j++)
                    if (has[j]) behind_by[j] = fabs(asked_sent[j] - at[j]);
                lag++;
            }
            if (trace) {
                fprintf(trace, "read %.3f at=%.0f,%.0f,%.0f,%.0f", (double)read_at, (double)real_at[0], (double)real_at[1], (double)real_at[2], (double)real_at[3]);
                fprintf(trace, " behind=%.0f,%.0f,%.0f,%.0f took=%.0fms\n", (double)behind_by[0], (double)behind_by[1], (double)behind_by[2], (double)behind_by[3], (read_at - asked_at) * 1e3);
            }
        }
    }
}

// one message for every joint that goes somewhere new
static void go(void) {
    char text[600];
    int n = 0;
    if (look_only) return;
    int k = snprintf(text, sizeof text, "{\"op\":\"publish\",\"topic\":\"/servo_controller\",\"msg\":{\"duration\":%.2f,\"position_unit\":\"pulse\",\"position\":[", BEAT);
    for (int j = 0; j < JOINTS; j++) {
        double aim = round(target[j]);
        if (aim == sent_to[j]) continue;
        k += snprintf(text + k, sizeof text - (size_t)k, "%s{\"id\":%d,\"position\":%.1f}", n++ ? "," : "", ID[j], aim);
        sent_to[j] = aim;
    }
    if (!n) return;
    snprintf(text + k, sizeof text - (size_t)k, "]}}");
    if (!say(text)) lost = true;
}

// A servo that was stopped far from where it was sent has something in its way,
// and would go on pushing. It is told to stay where it got to. An old reading
// is no place to send it to, though.
static void stay_if_held(int j) {
    double at = real_at[j];
    if (fabs(sent_to[j] - at) > HELD && now() - read_at < 0.3) target[j] = round(at);
}

static void *beat(void *arg) {
    double last = now(), asked = 0;
    int answered = reading, calls = 0;
    for (;;) {
        struct timespec nap = {0, (long)(BEAT * 1e9)};
        nanosleep(&nap, NULL);
        if (lost) continue;
        pthread_mutex_lock(&stepping);
        double t = now(), v[JOINTS];
        for (int j = 0; j < JOINTS; j++) {
            v[j] = speed[j];
            if (v[j] == 0) {
                stay_if_held(j);
                continue;
            }
            double step = v[j] * PER_RAD * (t - last), aim = target[j];
            if (fabs(step) > STEP) {
                if (!quiet) fprintf(stderr, "pincer1: a step of %.0f counts of the %s was cut to %.0f\n", step, NAME[j], STEP);
                step = step > 0 ? STEP : -STEP;
            }
            aim += step;
            if (aim < LOW[j] || aim > HIGH[j]) {
                aim = aim < LOW[j] ? LOW[j] : HIGH[j];
                if (!quiet) fprintf(stderr, "pincer1: %.0f counts is as far as the %s goes\n", aim, NAME[j]);
            }
            target[j] = aim;
        }
        go();
        last = t;
        pthread_mutex_unlock(&stepping);
        if (trace) {
            fprintf(trace, "beat %.3f speed=%.3f,%.3f,%.3f,%.3f", t, v[0], v[1], v[2], v[3]);
            fprintf(trace, " sent=%.0f,%.0f,%.0f,%.0f", (double)sent_to[0], (double)sent_to[1], (double)sent_to[2], (double)sent_to[3]);
            fprintf(trace, " at=%.0f,%.0f,%.0f,%.0f age=%.0fms\n", (double)real_at[0], (double)real_at[1], (double)real_at[2], (double)real_at[3], (t - read_at) * 1e3);
        }
        // where are they really? One question at a time, and again after a second without an answer
        if (reading != answered || t - asked > 1.0) {
            answered = reading;
            asked = t;
            ask(++calls);
        }
    }
    return arg;
}

static void start(void) {
    if (started) return;
    started = true;
    quiet = getenv("PINCER_QUIET") != NULL;
    look_only = getenv("PINCER_LOOK_ONLY") != NULL;
    if (getenv("PINCER_TRACE")) {
        trace = fopen(getenv("PINCER_TRACE"), "w");
        if (trace) setvbuf(trace, NULL, _IOLBF, 0);
    }
    open_link();
    if (!look_only) say("{\"op\":\"advertise\",\"topic\":\"/servo_controller\",\"type\":\"servo_controller_msgs/ServosPosition\"}");
    pthread_t t;
    pthread_create(&t, NULL, listen_to_it, NULL);
    // Nothing moves before it is known where every servo is. Now and then a
    // servo is missing from an answer, so the board is asked a few times.
    bool all = false;
    for (int tries = 0; tries < 5 && !all && !lost; tries++) {
        int before = reading;
        ask(0);
        for (double end = now() + 2; reading == before && !lost && now() < end;) usleep(10000);
        all = reading != before;
        for (int j = 0; j < JOINTS; j++) all = all && seen[j];
    }
    if (!reading) give_up("the board doesn't say where the servos of the arm are");
    if (!all) give_up("a servo of the arm doesn't say where it is");
    for (int j = 0; j < JOINTS; j++) {
        target[j] = sent_to[j] = real_at[j];
        if (!quiet) fprintf(stderr, "pincer1: the %s servo is at %.0f counts\n", NAME[j], (double)real_at[j]);
        // A joint that starts outside its limits was put there by something
        // else, and the first step would pull it back in at full speed.
        bool out = real_at[j] < LOW[j] || real_at[j] > HIGH[j];
        if (out && !look_only) give_up("a joint of the arm is outside the limits of this driver, so nothing moves");
    }
    lag = 1; // they were sent nowhere yet, so they are not behind
    pthread_create(&t, NULL, beat, NULL);
}

// Each answer of the board is given once, so a board that has gone quiet
// looks quiet.
static bool angle(int j, double *out) {
    start();
    int r = reading;
    if (lost || !seen[j] || r == given_angle[j]) return false;
    given_angle[j] = r;
    *out = (real_at[j] - REST[j]) / PER_RAD;
    return true;
}

static bool behind(int j, double *out) {
    start();
    int r = lag;
    if (lost || r == given_lag[j]) return false;
    given_lag[j] = r;
    *out = behind_by[j] / PER_RAD;
    return true;
}

// sensor fn pan_angle() -> rad? fresh ...   from where the joint rests, and the three others
bool pan_angle(double *out) { return angle(0, out); }
bool shoulder_angle(double *out) { return angle(1, out); }
bool elbow_angle(double *out) { return angle(2, out); }
bool tilt_angle(double *out) { return angle(3, out); }

// sensor fn pan_behind() -> rad? fresh ...   how far the servo is from where it was sent
bool pan_behind(double *out) { return behind(0, out); }
bool shoulder_behind(double *out) { return behind(1, out); }
bool elbow_behind(double *out) { return behind(2, out); }
bool tilt_behind(double *out) { return behind(3, out); }

static void set_speed(int j, double v) {
    double was = atomic_exchange(&speed[j], v); // the thread takes a new speed from here
    if (v != 0 || was == 0 || !started) return;
    // Stopped. This can come at any moment, also from the end of a program that
    // crashed, so it doesn't wait long for the thread to finish a step.
    for (int tries = 0; tries < 30; tries++) {
        if (!pthread_mutex_trylock(&stepping)) {
            stay_if_held(j);
            go();
            pthread_mutex_unlock(&stepping);
            return;
        }
        usleep(1000);
    }
}

// motor fn pan_speed(v: Speed), and the three others
void pan_speed(double v) { set_speed(0, v); }
void shoulder_speed(double v) { set_speed(1, v); }
void elbow_speed(double v) { set_speed(2, v); }
void tilt_speed(double v) { set_speed(3, v); }
