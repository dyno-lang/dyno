// The C side of pincer1.dy: the pan joint of Pincer1's arm, reached through the
// rosbridge websocket that runs on the robot.
//
// The servo takes a position and a time to get there. Dyno sends a speed, and a
// thread here turns the speed into the next position ten times a second, so
// stopping means that the servo stays where it is. Where the servo really is
// gets asked of the board that drives it, on the same thread, and the sensor
// functions give each answer once.
//
// With PINCER_LOOK_ONLY set, nothing is ever sent to the servo: the readings
// work and the motor does nothing.
#include <math.h>
#include <stdatomic.h>
#include <time.h>

#include "rosbridge.h"

#define SERVO 19            // the pan joint
#define ZERO 500.0          // counts where the arm looks straight ahead
#define PER_RAD 238.732     // counts in a radian: a thousand over 240 degrees
#define BEAT 0.1            // seconds from one small move to the next
#define FAR 130.0           // counts the joint may ever get from where it started, whatever Dyno says
#define STEP 30.0           // counts it may be sent in one beat, whatever Dyno says
#define HELD 30.0           // counts: stopped this far from where it was sent, something holds it, and it is told to stay

static pthread_mutex_t stepping = PTHREAD_MUTEX_INITIALIZER;
static _Atomic double speed;                 // rad/s, what Dyno sent last
static _Atomic double real_at, behind_by;    // counts
static _Atomic double read_at;               // when the board last said where the servo is
static _Atomic int reading, lag;             // counts up with every answer of the board
static int given_angle, given_lag;
static double began_at;
static _Atomic double target, sent_to;       // counts: where it is going, and where it was told to go last
static _Atomic bool lost;
static bool started, quiet, look_only;
static FILE *trace;                          // PINCER_TRACE=file: a line for every beat and every answer
static _Atomic double asked_at, asked_sent;   // when the board was asked last, and where the servo had been sent then

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec * 1e-9;
}

// The board's answer has one row for each servo that was asked about, and in a
// row `"position": [508]`, or `[]` when the servo said nothing.
static bool place_in(const char *text, double *at) {
    const char *p = strstr(text, "\"position\"");
    if (!p) return false;
    p = strchr(p, '[');
    if (!p) return false;
    char *end;
    double v = strtod(p + 1, &end);
    if (end == p + 1) return false;
    *at = v;
    return true;
}

static void *listen_to_it(void *arg) {
    for (;;) {
        char *text = hear();
        if (!text) {
            lost = true;
            return arg;
        }
        double at;
        if (strstr(text, "service_response") && strstr(text, "\"dyno") && place_in(text, &at)) {
            real_at = at;
            read_at = now();
            reading++;
            // How far behind it is: against where it had been sent when the
            // question went out. Against where it is sent now, an answer that
            // took long makes a servo that moves look held.
            if (!strstr(text, "\"dyno0\"")) {
                behind_by = fabs(asked_sent - at);
                lag++;
            }
            if (trace) fprintf(trace, "read %.3f at=%.0f behind=%.0f took=%.0fms\n", read_at, at, (double)behind_by, (read_at - asked_at) * 1e3);
        }
    }
}

static void go_to(double aim) {
    char text[300];
    if (look_only) return;
    snprintf(text, sizeof text, "{\"op\":\"publish\",\"topic\":\"/servo_controller\",\"msg\":{\"duration\":%.2f,\"position_unit\":\"pulse\",\"position\":[{\"id\":%d,\"position\":%.1f}]}}", BEAT, SERVO, aim);
    if (!say(text)) lost = true;
    sent_to = aim;
}

// A servo that was stopped far from where it was sent has something in its way,
// and would go on pushing. It is told to stay where it got to. An old reading
// is no place to send it to, though.
static void stay_if_held(void) {
    double at = real_at;
    if (fabs(sent_to - at) > HELD && now() - read_at < 0.3) {
        target = at;
        go_to(round(at));
    }
}

static void *beat(void *arg) {
    char text[300];
    double last = now(), asked = 0;
    int answered = reading, calls = 0;
    for (;;) {
        struct timespec nap = {0, (long)(BEAT * 1e9)};
        nanosleep(&nap, NULL);
        if (lost) continue;
        pthread_mutex_lock(&stepping);
        double t = now(), v = speed;
        if (v != 0) {
            double step = v * PER_RAD * (t - last), aim = target;
            if (fabs(step) > STEP) {
                if (!quiet) fprintf(stderr, "pincer1: a step of %.0f counts was cut to %.0f\n", step, STEP);
                step = step > 0 ? STEP : -STEP;
            }
            aim += step;
            if (fabs(aim - began_at) > FAR) {
                if (!quiet) fprintf(stderr, "pincer1: %.0f counts from the start is as far as this goes\n", FAR);
                aim = began_at + (aim > began_at ? FAR : -FAR);
            }
            target = aim;
            if (round(aim) != sent_to) go_to(round(aim));
        } else {
            stay_if_held();
        }
        last = t;
        pthread_mutex_unlock(&stepping);
        if (trace) fprintf(trace, "beat %.3f speed=%.3f sent=%.0f at=%.0f age=%.0fms\n", t, v, (double)sent_to, (double)real_at, (t - read_at) * 1e3);
        // where is it really? One question at a time, and again after a second without an answer
        if (reading != answered || t - asked > 1.0) {
            answered = reading;
            asked = t;
            asked_at = now();
            asked_sent = sent_to;
            snprintf(text, sizeof text, "{\"op\":\"call_service\",\"service\":\"/ros_robot_controller/bus_servo/get_state\",\"args\":{\"cmd\":[{\"id\":%d,\"get_position\":1}]},\"id\":\"dyno%d\"}", SERVO, ++calls);
            if (!say(text)) lost = true;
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
    // nothing moves before it is known where the servo is
    for (int tries = 0; tries < 3 && !reading; tries++) {
        char text[300];
        snprintf(text, sizeof text, "{\"op\":\"call_service\",\"service\":\"/ros_robot_controller/bus_servo/get_state\",\"args\":{\"cmd\":[{\"id\":%d,\"get_position\":1}]},\"id\":\"dyno0\"}", SERVO);
        asked_at = now();
        say(text);
        for (double end = now() + 2; !reading && !lost && now() < end;) usleep(10000);
    }
    if (!reading) give_up("the board doesn't say where the pan servo is");
    began_at = target = sent_to = real_at;
    lag = 1; // it was sent nowhere yet, so it is not behind
    if (!quiet) fprintf(stderr, "pincer1: the pan servo is at %.0f counts\n", began_at);
    pthread_create(&t, NULL, beat, NULL);
}

// sensor fn pan_angle() -> rad? fresh ...
bool pan_angle(double *out) {
    start();
    int r = reading;
    if (lost || r == given_angle) return false;
    given_angle = r;
    *out = (real_at - ZERO) / PER_RAD;
    return true;
}

// sensor fn pan_behind() -> rad? fresh ...   how far the servo is from where it was sent
bool pan_behind(double *out) {
    start();
    int r = lag;
    if (lost || r == given_lag) return false;
    given_lag = r;
    *out = behind_by / PER_RAD;
    return true;
}

// motor fn pan_speed(v: Speed)
void pan_speed(double v) {
    double was = atomic_exchange(&speed, v); // the thread takes a new speed from here
    if (v != 0 || was == 0 || !started) return;
    // Stopped. This can come at any moment, also from the end of a program that
    // crashed, so it doesn't wait long for the thread to finish a step.
    for (int tries = 0; tries < 30; tries++) {
        if (!pthread_mutex_trylock(&stepping)) {
            stay_if_held();
            pthread_mutex_unlock(&stepping);
            return;
        }
        usleep(1000);
    }
}
