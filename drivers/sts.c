// Feetech STS and SMS bus servos. sts.h says how a hw.c uses this, README.md
// what it does on the bus, and bus.h has the part that all drivers share.
//
// Written from Feetech's documents and tried against a stand-in that speaks
// the protocol (standin.py). Never run on a real servo.
#include "sts.h"
#include "bus.h"

// The numbers of the servo. A place is a step of its turn, counted from one end.
#define STS_STEPS 4096.0 // steps in a whole turn
#define STS_ZERO 2048    // the step that is 0 rad: the middle
#define STS_LAST 4095    // the last step. The first is 0
#define STS_BAUD 1000000 // as the servos are sold

// addresses in the memory of a servo
enum { STS_MODE = 33, STS_POWER = 40, STS_GOAL = 42, STS_PLACE = 56 };
// instructions, and the id that every servo hears
enum { STS_READ = 0x02, STS_WRITE_MANY = 0x83, STS_ALL = 0xFE };

// A packet is FF FF, the id, the count of what follows, an instruction (an
// answer has the state of the servo there), the values, and this checksum
// over everything behind FF FF.
static uint8_t sts_sum(const uint8_t *p, int n) {
    unsigned sum = 0;
    for (int i = 2; i < n; i++) sum += p[i];
    return (uint8_t)~sum;
}

static int sts_frame(const uint8_t *p, int n) {
    if ((n > 0 && p[0] != 0xFF) || (n > 1 && p[1] != 0xFF)) return -1;
    if (n > 2 && p[2] == 0xFF) return -1; // three FF: the packet starts one further on
    if (n > 3 && (p[3] < 2 || p[3] + 4 > BUS_PACKET)) return -1;
    if (n < 4 || n < p[3] + 4) return 0;
    return sts_sum(p, p[3] + 3) == p[p[3] + 3] ? p[3] + 4 : -1;
}

// From the servo that was asked, and as long as the question wanted. The
// question itself, back from a bus that echoes, has another length.
static bool sts_answers(const uint8_t *asked, const uint8_t *got) {
    return got[2] == asked[2] && got[3] == asked[6] + 2;
}

// Reads `n` bytes at `from` in the memory of a servo.
static bool sts_read(struct bus *b, int id, int from, int n, uint8_t *out) {
    uint8_t q[8] = {0xFF, 0xFF, (uint8_t)id, 4, STS_READ, (uint8_t)from, (uint8_t)n}, a[BUS_PACKET];
    q[7] = sts_sum(q, 7);
    if (!bus_ask(b, q, 8, a)) return false;
    memcpy(out, a + 5, (size_t)n);
    return true;
}

// Writes `size` bytes at `to` in the memory of several servos, in one packet
// that none of them answers. The low byte goes first.
static void sts_write(struct bus *b, int to, int size, const int *id, const int *value, int n) {
    uint8_t p[8 + 3 * BUS_MOST] = {0xFF, 0xFF, STS_ALL, (uint8_t)((size + 1) * n + 4), STS_WRITE_MANY, (uint8_t)to, (uint8_t)size};
    int k = 7;
    for (int i = 0; i < n; i++) {
        p[k++] = (uint8_t)id[i];
        for (int j = 0; j < size; j++) p[k++] = (uint8_t)(value[i] >> (8 * j));
    }
    p[k] = sts_sum(p, k);
    bus_put(b, p, k + 1);
}

// Mode 0 is the one where a servo goes to a place. The mode is kept when the
// power is off, so the driver doesn't change it: a servo in another mode
// counts as not there.
static bool sts_fits(struct bus *b, int id) {
    uint8_t mode;
    return sts_read(b, id, STS_MODE, 1, &mode) && mode == 0;
}

// Four bytes, the place and the speed behind it, though two would do. An
// answer of two bytes is as long as a question, and on a bus that echoes the
// two could be mixed up.
static bool sts_where(struct bus *b, int id, int *step) {
    uint8_t d[4];
    if (!sts_read(b, id, STS_PLACE, 4, d)) return false;
    *step = d[0] | (d[1] & 0x7F) << 8;
    if (d[1] & 0x80) *step = -*step; // the top bit is the sign
    return true;
}

static void sts_hold(struct bus *b, int id, int step) {
    int on = 1;
    sts_write(b, STS_GOAL, 2, &id, &step, 1);
    sts_write(b, STS_POWER, 1, &id, &on, 1);
}

static void sts_go(struct bus *b, const int *id, const int *step, int n) { sts_write(b, STS_GOAL, 2, id, step, n); }

static const struct kind sts = {"sts", "STS_PORT", "STS_BAUD", STS_BAUD, STS_STEPS / 6.283185307179586, STS_ZERO, 0, STS_LAST, sts_frame, sts_answers, sts_fits, sts_where, sts_hold, sts_go};

bool sts_angle(sts_bus *bus, int id, double *out) { return bus_angle(&bus->bus, &sts, bus->port, bus->baud, id, out); }

void sts_speed(sts_bus *bus, int id, double v) { bus_speed(&bus->bus, &sts, bus->port, bus->baud, id, v); }
