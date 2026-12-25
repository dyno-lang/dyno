// The C side of pincer1.dy: the pan joint of Pincer1's arm, reached through the
// rosbridge websocket that runs on the robot.
//
// The servo takes a position and a time to get there. Dyno sends a speed, and a
// thread here turns the speed into the next position ten times a second, so
// stopping means that the servo stays where it is. Where the servo really is
// gets asked of the board that drives it, on the same thread, and the sensor
// functions give each answer once.
//
// PINCER_URL says where the robot is: ws://, its address and the port of rosbridge.
// There is no default on purpose. With PINCER_LOOK_ONLY set, nothing is ever
// sent to the servo: the readings work and the motor does nothing.
#include <errno.h>
#include <math.h>
#include <netdb.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

#define SERVO 19            // the pan joint
#define ZERO 500.0          // counts where the arm looks straight ahead
#define PER_RAD 238.732     // counts in a radian: a thousand over 240 degrees
#define BEAT 0.1            // seconds from one small move to the next
#define FAR 130.0           // counts the joint may ever get from where it started, whatever Dyno says
#define STEP 30.0           // counts it may be sent in one beat, whatever Dyno says
#define HELD 30.0           // counts: stopped this far from where it was sent, something holds it, and it is told to stay

static int sock = -1;
static pthread_mutex_t writing = PTHREAD_MUTEX_INITIALIZER, stepping = PTHREAD_MUTEX_INITIALIZER;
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
static _Atomic double asked_at;

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec * 1e-9;
}

static void give_up(const char *why) {
    fprintf(stderr, "pincer1: %s\n", why);
    exit(2);
}

// ---- a websocket, as much of one as rosbridge needs ----

static bool put(const void *p, size_t n) {
    const char *c = p;
    while (n) {
        ssize_t k = send(sock, c, n, 0);
        if (k <= 0) return false;
        c += k;
        n -= (size_t)k;
    }
    return true;
}

static bool take(void *p, size_t n) {
    char *c = p;
    while (n) {
        ssize_t k = recv(sock, c, n, 0);
        if (k <= 0) return false;
        c += k;
        n -= (size_t)k;
    }
    return true;
}

// one frame from this side: masked, as a client has to
static bool frame(int kind, const char *text, size_t n) {
    unsigned char head[14], mask[4] = {0x3a, 0x91, 0x5c, 0x07};
    size_t h = 0;
    static char out[4096];
    if (n > sizeof out) return false;
    head[h++] = 0x80 | kind;
    if (n < 126) {
        head[h++] = 0x80 | (unsigned char)n;
    } else {
        head[h++] = 0x80 | 126;
        head[h++] = (unsigned char)(n >> 8);
        head[h++] = (unsigned char)n;
    }
    memcpy(head + h, mask, 4);
    h += 4;
    pthread_mutex_lock(&writing);
    for (size_t i = 0; i < n; i++) out[i] = text[i] ^ mask[i % 4];
    bool ok = put(head, h) && put(out, n);
    pthread_mutex_unlock(&writing);
    return ok;
}

static bool say(const char *json) { return frame(1, json, strlen(json)); }

// the next whole text message, or NULL when the link is gone
static char *hear(void) {
    static char *text;
    static size_t room;
    size_t have = 0;
    for (;;) {
        unsigned char h[2], more[8];
        if (!take(h, 2)) return NULL;
        uint64_t n = h[1] & 0x7f;
        if (n == 126) {
            if (!take(more, 2)) return NULL;
            n = (uint64_t)more[0] << 8 | more[1];
        } else if (n == 127) {
            if (!take(more, 8)) return NULL;
            n = 0;
            for (int i = 0; i < 8; i++) n = n << 8 | more[i];
        }
        if (n > 64u << 20) return NULL;
        if (have + n + 1 > room) {
            room = (have + n + 1) * 2;
            text = realloc(text, room);
            if (!text) return NULL;
        }
        if (!take(text + have, n)) return NULL;
        int kind = h[0] & 0x0f;
        if (kind == 9) { // a ping wants its own words back
            frame(10, text + have, n < 125 ? n : 125);
            continue;
        }
        if (kind == 8) return NULL;
        if (kind == 10) continue;
        have += n;
        if (h[0] & 0x80) {
            text[have] = 0;
            return text;
        }
    }
}

static void open_link(void) {
    const char *url = getenv("PINCER_URL");
    char host[200], port[16] = "9090", ask[600], got[2048];
    if (!url || strncmp(url, "ws://", 5)) give_up("say where the robot is: PINCER_URL=ws://ROBOT:9090");
    snprintf(host, sizeof host, "%s", url + 5);
    host[strcspn(host, "/")] = 0;
    char *colon = strrchr(host, ':');
    if (colon) {
        snprintf(port, sizeof port, "%s", colon + 1);
        *colon = 0;
    }
    struct addrinfo want = {.ai_socktype = SOCK_STREAM}, *found;
    if (getaddrinfo(host, port, &want, &found)) give_up("can't find the robot's address");
    sock = socket(found->ai_family, found->ai_socktype, found->ai_protocol);
    struct timeval soon = {2, 0};
    setsockopt(sock, SOL_SOCKET, SO_SNDTIMEO, &soon, sizeof soon);
    setsockopt(sock, SOL_SOCKET, SO_RCVTIMEO, &soon, sizeof soon);
    if (sock < 0 || connect(sock, found->ai_addr, found->ai_addrlen)) give_up("nothing answers at PINCER_URL. Is the robot on, and rosbridge running?");
    freeaddrinfo(found);
    int n = snprintf(ask, sizeof ask, "GET / HTTP/1.1\r\nHost: %s:%s\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ZHlub3BpbmNlcjFkeW5vcA==\r\nSec-WebSocket-Version: 13\r\n\r\n", host, port);
    if (!put(ask, (size_t)n)) give_up("the robot hung up");
    size_t have = 0;
    while (have < sizeof got - 1 && !(have >= 4 && !memcmp(got + have - 4, "\r\n\r\n", 4))) {
        if (!take(got + have, 1)) give_up("the robot didn't answer like rosbridge");
        have++;
    }
    got[have] = 0;
    if (!strstr(got, " 101 ")) give_up("the robot didn't answer like rosbridge");
    struct timeval never = {0, 0};
    setsockopt(sock, SOL_SOCKET, SO_RCVTIMEO, &never, sizeof never);
}

// ---- the servo ----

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
            if (trace) fprintf(trace, "read %.3f at=%.0f took=%.0fms\n", read_at, at, (read_at - asked_at) * 1e3);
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
        behind_by = fabs(sent_to - real_at);
        lag++;
        pthread_mutex_unlock(&stepping);
        if (trace) fprintf(trace, "beat %.3f speed=%.3f sent=%.0f at=%.0f age=%.0fms\n", t, v, (double)sent_to, (double)real_at, (t - read_at) * 1e3);
        // where is it really? One question at a time, and again after a second without an answer
        if (reading != answered || t - asked > 1.0) {
            answered = reading;
            asked = t;
            asked_at = now();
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
