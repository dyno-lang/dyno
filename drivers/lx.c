// Hiwonder and LewanSoul bus servos. lx.h says how a hw.c uses this,
// README.md what it does on the bus, and bus.h has the part that all drivers
// share.
//
// Written from the maker's protocol document and tried against a stand-in
// that speaks the protocol (standin.py). Never run on a real servo.
#include "lx.h"
#include "bus.h"

// The numbers of the servo. A place is a count from one end of its turn,
// which is 240 degrees wide.
#define LX_COUNTS 1000.0 // counts in those 240 degrees
#define LX_ZERO 500      // the count that is 0 rad: the middle
#define LX_LAST 1000     // the last count. The first is 0
#define LX_BAUD 115200   // the only rate these servos have
#define LX_OVER 10       // milliseconds a servo gets for each small move: a round of the bus

// commands
enum { LX_MOVE = 1, LX_PLACE = 28, LX_MODE = 30, LX_POWER = 31 };

// A packet is 55 55, the id, the count of what follows and itself, a command,
// the values, and this checksum over everything behind 55 55.
static uint8_t lx_sum(const uint8_t *p, int n) {
    unsigned sum = 0;
    for (int i = 2; i < n; i++) sum += p[i];
    return (uint8_t)~sum;
}

// Builds a packet in `p` and gives its length.
static int lx_packet(uint8_t *p, int id, int command, const uint8_t *value, int n) {
    p[0] = p[1] = 0x55;
    p[2] = (uint8_t)id;
    p[3] = (uint8_t)(n + 3);
    p[4] = (uint8_t)command;
    for (int i = 0; i < n; i++) p[5 + i] = value[i];
    p[5 + n] = lx_sum(p, 5 + n);
    return n + 6;
}

static int lx_frame(const uint8_t *p, int n) {
    if ((n > 0 && p[0] != 0x55) || (n > 1 && p[1] != 0x55)) return -1;
    if (n > 3 && (p[3] < 3 || p[3] + 3 > BUS_PACKET)) return -1;
    if (n < 4 || n < p[3] + 3) return 0;
    return lx_sum(p, p[3] + 2) == p[p[3] + 2] ? p[3] + 3 : -1;
}

// From the servo that was asked, to the command that was sent, and with
// values, which a question doesn't have.
static bool lx_answers(const uint8_t *asked, const uint8_t *got) {
    return got[2] == asked[2] && got[4] == asked[4] && got[3] > 3;
}

// Asks a servo with a command that has no values, and gives the `n` values of the answer.
static bool lx_read(struct bus *b, int id, int command, int n, uint8_t *out) {
    uint8_t q[6], a[BUS_PACKET];
    if (!bus_ask(b, q, lx_packet(q, id, command, NULL, 0), a) || a[3] != n + 3) return false;
    memcpy(out, a + 5, (size_t)n);
    return true;
}

static void lx_write(struct bus *b, int id, int command, const uint8_t *value, int n) {
    uint8_t p[16];
    bus_put(b, p, lx_packet(p, id, command, value, n));
}

// Mode 0 is a servo that goes to a place, mode 1 a wheel. The mode is kept
// when the power is off, so the driver doesn't change it: a servo that is
// set to be a wheel counts as not there.
static bool lx_fits(struct bus *b, int id) {
    uint8_t d[4];
    return lx_read(b, id, LX_MODE, 4, d) && d[0] == 0;
}

static bool lx_where(struct bus *b, int id, int *count) {
    uint8_t d[2];
    if (!lx_read(b, id, LX_PLACE, 2, d)) return false;
    *count = (int16_t)(d[0] | d[1] << 8); // it can be a little below 0
    return true;
}

// A move: the place, and the time to get there, each with its low byte first.
// These servos have no packet for several at once, so each gets its own, and
// none of them answers it.
static void lx_go(struct bus *b, const int *id, const int *count, int n) {
    for (int i = 0; i < n; i++) {
        uint8_t move[4] = {(uint8_t)count[i], (uint8_t)(count[i] >> 8), LX_OVER, 0};
        lx_write(b, id[i], LX_MOVE, move, 4);
    }
}

static void lx_hold(struct bus *b, int id, int count) {
    uint8_t on = 1;
    lx_go(b, &id, &count, 1);
    lx_write(b, id, LX_POWER, &on, 1);
}

static const struct kind lx = {"lx", "LX_PORT", "LX_BAUD", LX_BAUD, LX_COUNTS / (240.0 / 360.0 * 6.283185307179586), LX_ZERO, 0, LX_LAST, lx_frame, lx_answers, lx_fits, lx_where, lx_hold, lx_go};

bool lx_angle(lx_bus *bus, int id, double *out) { return bus_angle(&bus->bus, &lx, bus->port, bus->baud, id, out); }

void lx_speed(lx_bus *bus, int id, double v) { bus_speed(&bus->bus, &lx, bus->port, bus->baud, id, v); }
