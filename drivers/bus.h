// What the drivers here share: the serial port, the thread that talks to the
// servos, and how a reading and a speed get from one side to the other. Each
// driver includes it once. A hw.c includes sts.h, dxl.h or lx.h, not this.
//
// Written from the makers' documents and tried against a stand-in that speaks
// the protocols (standin.py). Never run on a real servo.
#ifdef _WIN32
#error "the servo drivers use termios and need Linux or macOS"
#endif
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/select.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>
#ifdef __linux__
#include <linux/serial.h>
#endif

#define BUS_ROUND 0.010  // seconds from one round of the bus to the next
#define BUS_ANSWER 0.030 // seconds a servo has for its answer
#define BUS_OLD 0.050    // seconds after which a reading is no longer handed over as new
#define BUS_LEAD 0.10    // radians the place a servo is sent to may be ahead of where it is
#define BUS_FIRST 0.050  // seconds the first question about a servo waits for its answer
#define BUS_STOP 0.050   // seconds a stop waits until the servo has been told
#define BUS_MOST 32      // servos on one bus
#define BUS_PACKET 64    // bytes: more than the longest answer

struct bus;

// What differs from one family of servos to the next.
struct kind {
    const char *name, *port, *rate; // for the one message, and the two environment variables
    int baud;                       // when nobody says another
    double per_rad;                 // steps in a radian
    int zero, low, high;            // the step that is 0 rad, and the first and last step there is
    int (*frame)(const uint8_t *p, int n);                     // the length of the packet at p. 0: not all here yet. -1: none starts here
    bool (*answers)(const uint8_t *asked, const uint8_t *got); // is this packet the answer to that question
    bool (*fits)(struct bus *b, int id);                       // is this a servo that goes where it is told
    bool (*where)(struct bus *b, int id, int *step);
    void (*hold)(struct bus *b, int id, int step);             // power on, staying at this step
    void (*go)(struct bus *b, const int *id, const int *step, int n);
};

struct servo {
    int id;
    // from the program to the thread
    atomic_int speed;  // thousandths of a step a second
    atomic_uint asked; // counts the calls of the motor
    // from the thread to the program
    atomic_uint told;  // the call that the servo has been told about
    atomic_uint turn;  // counts the readings, by two: odd while one is being written
    atomic_int at;     // the last reading, in steps
    atomic_uint at_ms; // when it came, in milliseconds since the port was opened
    // the program's own
    unsigned given;
    bool looked;
    // the thread's own
    double goal, read, again;
    int missed;
    bool known, on, moving, behind;
};

struct bus {
    const struct kind *kind;
    int fd;
    double began, quiet; // quiet: seconds after a question until nothing is on the wire any more
    atomic_int count;    // servos so far
    atomic_uint stops;   // counts the stops that were asked for
    unsigned seen;
    struct servo servo[BUS_MOST];
};

static double bus_now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
}

// Waits until the port has something to read, or with -1 only for the time.
// select is allowed in a signal handler, and it works on a serial port on
// macOS, where poll does not.
static bool bus_wait(int fd, double most) {
    struct timeval tv = {0, (int)(most * 1e6)};
    fd_set in;
    FD_ZERO(&in);
    if (fd >= 0) FD_SET(fd, &in);
    return select(fd + 1, fd >= 0 ? &in : NULL, NULL, NULL, &tv) > 0;
}

static void bus_put(struct bus *b, const uint8_t *p, int n) {
    for (double end = bus_now() + 0.02; n > 0 && bus_now() < end;) {
        ssize_t k = write(b->fd, p, (size_t)n);
        if (k > 0) {
            p += k;
            n -= (int)k;
        } else if (errno == EAGAIN || errno == EINTR) {
            bus_wait(-1, 0.0005);
        } else {
            return;
        }
    }
}

static bool bus_hurry(struct bus *b) { return atomic_load(&b->stops) != b->seen; }

// Milliseconds since the port was opened. After 49 days the count starts
// again from 0, and the difference of two of them is still right.
static unsigned bus_ms(const struct bus *b, double t) { return (unsigned)(uint64_t)((t - b->began) * 1000); }

// A servo can stand a little past the ends of its turn. It is not sent there.
static double bus_inside(const struct kind *k, double step) { return fmin(fmax(step, k->low), k->high); }

// Sends a question and waits for its answer, which goes to `a`. The answer may
// come in pieces, behind the question itself on a bus that echoes, and behind
// bytes that are no packet. Whatever is no whole packet with a right checksum
// is skipped a byte at a time until one starts. False after BUS_ANSWER, and
// sooner when a stop is waiting and the wire is free again.
static bool bus_ask(struct bus *b, const uint8_t *q, int qn, uint8_t *a) {
    uint8_t in[2 * BUS_PACKET];
    int have = 0;
    tcflush(b->fd, TCIFLUSH); // what came too late for the question before
    bus_put(b, q, qn);
    for (double sent = bus_now();;) {
        int n = b->kind->frame(in, have);
        if (n > 0 && b->kind->answers(q, in)) {
            memcpy(a, in, (size_t)n);
            return true;
        }
        if (n != 0) {
            n = n > 0 ? n : 1;
            have -= n;
            memmove(in, in + n, (size_t)have);
            continue;
        }
        double waited = bus_now() - sent;
        if (waited > BUS_ANSWER || (waited > b->quiet && bus_hurry(b))) return false;
        if (!bus_wait(b->fd, 0.001)) continue;
        ssize_t k = read(b->fd, in + have, sizeof in - (size_t)have);
        if (k > 0) have += (int)k;
        else bus_wait(-1, 0.001); // a port that is gone says that it has something
    }
}

// The thread. A round: every servo that is driven gets the next place to go,
// then every servo is asked where it is.
static void *bus_run(void *arg) {
    struct bus *b = arg;
    const struct kind *k = b->kind;
    double last = bus_now();
    for (;;) {
        // a computer that slept, or a program that was paused, makes no jump
        double t = bus_now(), dt = fmin(t - last, 0.05), lead = BUS_LEAD * k->per_rad;
        int n = atomic_load(&b->count), id[BUS_MOST], step[BUS_MOST], going = 0;
        unsigned asked[BUS_MOST];
        bool stopping = false;
        last = t;
        b->seen = atomic_load(&b->stops);
        for (int i = 0; i < n; i++) {
            struct servo *s = &b->servo[i];
            asked[i] = atomic_load(&s->asked);
            double v = atomic_load(&s->speed) / 1000.0, at = atomic_load(&s->at);
            bool fresh = s->known && t - s->read < BUS_OLD;
            if (v == 0 && asked[i] != atomic_load(&s->told)) stopping = true;
            if (v != 0 && fresh) {
                if (!s->on) {
                    s->goal = bus_inside(k, at);
                    k->hold(b, s->id, (int)s->goal);
                    s->on = true;
                }
                // The speed becomes the next place by the clock. The place
                // never gets further than the lead from where the servo is, so
                // one that is held or too slow is not sent on and on.
                double next = s->goal + v * dt, far = at + (v > 0 ? lead : -lead);
                s->behind = v > 0 ? next > far : next < far;
                if (s->behind) next = v > 0 ? fmax(s->goal, far) : fmin(s->goal, far);
                s->goal = bus_inside(k, next);
                s->moving = true;
            } else if (v == 0 && s->moving) {
                // Stopped: the place stays, and the servo comes to rest there, a
                // little ahead of where it is now. One that was a whole lead
                // behind would go on pushing, so it stays where it got to.
                if (fresh && s->behind) s->goal = bus_inside(k, at);
                s->moving = false;
            }
            if (s->on) {
                id[going] = s->id;
                step[going++] = (int)lround(s->goal);
            }
        }
        if (going) k->go(b, id, step, going);
        if (stopping) tcdrain(b->fd); // out of this computer, before the stop hears that it was sent
        for (int i = 0; i < n; i++) atomic_store(&b->servo[i].told, asked[i]);

        for (int i = 0; i < n && !bus_hurry(b); i++) {
            struct servo *s = &b->servo[i];
            int at;
            if (bus_now() < s->again) continue;
            if ((s->known || k->fits(b, s->id)) && k->where(b, s->id, &at)) {
                s->known = true;
                s->missed = 0;
                s->read = bus_now();
                atomic_fetch_add(&s->turn, 1);
                atomic_store(&s->at, at);
                atomic_store(&s->at_ms, bus_ms(b, s->read));
                atomic_fetch_add(&s->turn, 1);
            } else if (!bus_hurry(b) && ++s->missed >= 3) {
                s->again = bus_now() + 0.5; // a servo that is not there doesn't hold up the others
            }
        }
        // until the next round, a stop, or a servo that is new
        while (!bus_hurry(b) && atomic_load(&b->count) == n && bus_now() < t + BUS_ROUND) bus_wait(-1, 0.001);
    }
    return NULL;
}

static bool bus_rate(int fd, int baud) {
    struct termios t;
    if (baud <= 0 || tcgetattr(fd, &t) != 0) return false;
    cfmakeraw(&t);
    t.c_cflag = (t.c_cflag & ~(tcflag_t)(CSTOPB | CRTSCTS)) | CLOCAL | CREAD;
    t.c_cc[VMIN] = 0;
    t.c_cc[VTIME] = 0;
#ifdef __linux__
    static const int rates[][2] = {{9600, B9600}, {19200, B19200}, {38400, B38400}, {57600, B57600}, {115200, B115200}, {230400, B230400}, {460800, B460800}, {500000, B500000}, {921600, B921600}, {1000000, B1000000}, {2000000, B2000000}, {3000000, B3000000}, {4000000, B4000000}};
    speed_t speed = 0;
    for (size_t i = 0; i < sizeof rates / sizeof *rates; i++) {
        if (rates[i][0] == baud) speed = (speed_t)rates[i][1];
    }
    if (!speed) {
        errno = EINVAL;
        return false;
    }
    cfsetspeed(&t, speed);
    if (tcsetattr(fd, TCSANOW, &t) != 0) return false;
    // An FTDI adapter keeps what it has heard for 16 ms unless it is asked not to.
    struct serial_struct port;
    if (ioctl(fd, TIOCGSERIAL, &port) == 0) {
        port.flags |= ASYNC_LOW_LATENCY;
        ioctl(fd, TIOCSSERIAL, &port);
    }
    return true;
#elif defined(__APPLE__)
    // A Mac sets a rate that termios has no name for in a call of its own
    // (IOSSIOSPEED). A port that doesn't know the call is no serial port but a
    // pseudo-terminal, and any rate is right for that.
    speed_t speed = (speed_t)baud;
    cfsetspeed(&t, B38400);
    return tcsetattr(fd, TCSANOW, &t) == 0 && (ioctl(fd, _IOW('T', 2, speed_t), &speed) == 0 || errno == ENOTTY);
#else
    cfsetspeed(&t, (speed_t)baud);
    return tcsetattr(fd, TCSANOW, &t) == 0;
#endif
}

// Opens the port and starts the thread. Without a port there is one line on
// stderr, and from then on no reading and no move.
static struct bus *bus_open(const struct kind *k, const char *port, int baud) {
    static struct bus none = {.fd = -1};
    struct bus *b = calloc(1, sizeof *b);
    if (!b) return &none;
    b->kind = k;
    b->fd = -1;
    b->began = bus_now();
    if (!port) port = getenv(k->port);
    if (!baud) baud = getenv(k->rate) ? atoi(getenv(k->rate)) : k->baud;
    b->quiet = 300.0 / (baud > 0 ? baud : 1) + 0.0015; // thirty bytes at this rate, and the wait of the adapter
    if (!port) {
        fprintf(stderr, "%s: no port, so no servo. Name it, as in %s=/dev/ttyUSB0\n", k->name, k->port);
        return b;
    }
    int fd = open(port, O_RDWR | O_NOCTTY | O_NONBLOCK | O_CLOEXEC);
    bool ok = fd >= 0 && fd < FD_SETSIZE && bus_rate(fd, baud);
    if (ok) {
        // the thread takes no signals, so a handler never runs in the middle of its work
        sigset_t all, old;
        pthread_t thread;
        sigfillset(&all);
        pthread_sigmask(SIG_SETMASK, &all, &old);
        b->fd = fd;
        ok = pthread_create(&thread, NULL, bus_run, b) == 0;
        pthread_sigmask(SIG_SETMASK, &old, NULL);
        if (ok) pthread_detach(thread);
    }
    if (!ok) {
        fprintf(stderr, "%s: can't open %s at %d baud, so no servo: %s\n", k->name, port, baud, strerror(errno));
        if (fd >= 0) close(fd);
        b->fd = -1;
    }
    return b;
}

// The servo with this id, new if it was not asked about before. Only for the
// thread of the program, and never in a signal handler.
static struct servo *bus_servo(struct bus **bus, const struct kind *k, const char *port, int baud, int id) {
    // a stop may read this from another thread at any moment
    if (!*bus) __atomic_store_n(bus, bus_open(k, port, baud), __ATOMIC_SEQ_CST);
    struct bus *b = *bus;
    int n = atomic_load(&b->count);
    for (int i = 0; i < n; i++) {
        if (b->servo[i].id == id) return &b->servo[i];
    }
    if (b->fd < 0 || n == BUS_MOST) return NULL;
    b->servo[n].id = id;
    atomic_store(&b->count, n + 1);
    return &b->servo[n];
}

// A sensor: the angle of a joint in radians. Every reading is given once, and
// only while it is younger than BUS_OLD.
static bool bus_angle(struct bus **bus, const struct kind *k, const char *port, int baud, int id, double *out) {
    struct servo *s = bus_servo(bus, k, port, baud, id);
    if (!s) return false;
    struct bus *b = *bus;
    if (!s->looked) {
        // The first question waits for the first answer, so that a program can
        // ask where a joint is in its first line. Not while a joint turns.
        bool still = true;
        for (int i = 0, n = atomic_load(&b->count); i < n; i++) still = still && atomic_load(&b->servo[i].speed) == 0;
        for (double end = bus_now() + BUS_FIRST; still && atomic_load(&s->turn) == 0 && bus_now() < end;) bus_wait(-1, 0.001);
        s->looked = true;
    }
    unsigned turn = atomic_load(&s->turn);
    if (turn % 2 || turn == s->given) return false;
    int step = atomic_load(&s->at);
    unsigned ms = atomic_load(&s->at_ms);
    if (atomic_load(&s->turn) != turn) return false; // the thread was writing it: the next call has it
    s->given = turn;
    if (bus_ms(b, bus_now()) - ms > (unsigned)(BUS_OLD * 1000)) return false;
    *out = (step - k->zero) / k->per_rad;
    return true;
}

// A motor: the speed of a joint in radians a second.
static void bus_speed(struct bus **bus, const struct kind *k, const char *port, int baud, int id, double v) {
    int speed = fabs(v) < 1000 ? (int)lround(v * k->per_rad * 1000) : 0; // what is no number stops, too
    if (speed != 0) {
        struct servo *s = bus_servo(bus, k, port, baud, id);
        if (!s) return;
        atomic_store(&s->speed, speed);
        atomic_fetch_add(&s->asked, 1);
        return;
    }
    // A stop. Dyno sends it from a signal handler too, in the middle of
    // anything. So from here on there is no lock, no memory that is asked for
    // and no stdio, only numbers that the thread reads and a short wait.
    struct bus *b = __atomic_load_n(bus, __ATOMIC_SEQ_CST);
    struct servo *s = NULL;
    for (int i = 0, n = b ? atomic_load(&b->count) : 0; i < n; i++) {
        if (b->servo[i].id == id) s = &b->servo[i];
    }
    if (!s) return; // never driven, so there is nothing to stop
    if (atomic_exchange(&s->speed, 0) == 0 && atomic_load(&s->told) == atomic_load(&s->asked)) return; // it stands, and the servo knows
    unsigned mine = atomic_fetch_add(&s->asked, 1) + 1;
    atomic_fetch_add(&b->stops, 1); // the thread leaves what it is doing
    // The process may be gone right after this call. So it comes back when the
    // servo has been told to stay, or after BUS_STOP.
    for (double end = bus_now() + BUS_STOP; (int)(atomic_load(&s->told) - mine) < 0 && bus_now() < end;) bus_wait(-1, 0.0005);
}
