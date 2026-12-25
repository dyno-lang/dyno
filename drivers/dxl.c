// Dynamixel servos with Protocol 2.0. dxl.h says how a hw.c uses this,
// README.md what it does on the bus, and bus.h has the part that all drivers
// share.
//
// Written from the ROBOTIS e-Manual and tried against a stand-in that speaks
// the protocol (standin.py). Never run on a real servo.
#include "dxl.h"
#include "bus.h"

// The numbers of an X series servo. A place is a step of its turn, counted from one end.
#define DXL_STEPS 4096.0 // steps in a whole turn
#define DXL_ZERO 2048    // the step that is 0 rad: the middle
#define DXL_LAST 4095    // the last step. The first is 0
#define DXL_BAUD 57600   // as the servos are sold

// addresses in the control table of a servo
enum { DXL_MODE = 11, DXL_POWER = 64, DXL_GOAL = 116, DXL_PLACE = 132 };
// instructions, the mark of an answer, and the id that every servo hears
enum { DXL_READ = 0x02, DXL_ANSWER = 0x55, DXL_WRITE_MANY = 0x83, DXL_ALL = 0xFE };

// A packet is FF FF FD 00, the id, the count of what follows in two bytes, an
// instruction, the values, and this CRC over all of it in two bytes. An
// answer has 0x55 as its instruction and an error number as its first value.
// Every number has its low byte first.
static unsigned dxl_crc(const uint8_t *p, int n) {
    unsigned crc = 0;
    for (int i = 0; i < n; i++) {
        crc ^= (unsigned)p[i] << 8;
        for (int bit = 0; bit < 8; bit++) crc = crc & 0x8000 ? crc << 1 ^ 0x8005 : crc << 1;
    }
    return crc & 0xFFFF;
}

// Puts the length and the CRC around a packet that has `n` bytes so far.
static int dxl_close(uint8_t *p, int n) {
    p[5] = (uint8_t)(n - 5);
    p[6] = (uint8_t)((n - 5) >> 8);
    unsigned crc = dxl_crc(p, n);
    p[n] = (uint8_t)crc;
    p[n + 1] = (uint8_t)(crc >> 8);
    return n + 2;
}

static int dxl_frame(const uint8_t *p, int n) {
    static const uint8_t head[4] = {0xFF, 0xFF, 0xFD, 0x00};
    for (int i = 0; i < 4 && i < n; i++) {
        if (p[i] != head[i]) return -1;
    }
    if (n < 7) return 0;
    int all = (p[5] | p[6] << 8) + 7;
    if (all < 10 || all > BUS_PACKET) return -1;
    if (n < all) return 0;
    return dxl_crc(p, all - 2) == (unsigned)(p[all - 2] | p[all - 1] << 8) ? all : -1;
}

static bool dxl_answers(const uint8_t *asked, const uint8_t *got) { return got[4] == asked[4] && got[7] == DXL_ANSWER; }

// Reads `n` bytes at `from` in the control table of a servo. The protocol
// puts one more FD behind FF FF FD where that comes up inside the values. An
// answer with that is longer than expected and is not taken: a place inside
// the turn never has those bytes.
static bool dxl_read(struct bus *b, int id, int from, int n, uint8_t *out) {
    uint8_t q[14] = {0xFF, 0xFF, 0xFD, 0x00, (uint8_t)id, 0, 0, DXL_READ, (uint8_t)from, (uint8_t)(from >> 8), (uint8_t)n, 0}, a[BUS_PACKET];
    if (!bus_ask(b, q, dxl_close(q, 12), a)) return false;
    // the count of an answer: 0x55, the error, the values and the CRC. An
    // error of 0 is none, and its top bit only says that the servo has a
    // fault of its own.
    if ((a[5] | a[6] << 8) != n + 4 || (a[8] & 0x7F) != 0) return false;
    memcpy(out, a + 9, (size_t)n);
    return true;
}

// Writes `size` bytes at `to` in the control table of several servos, in one
// packet that none of them answers. The values here never have FF FF FD in them.
static void dxl_write(struct bus *b, int to, int size, const int *id, const int *value, int n) {
    uint8_t p[14 + 5 * BUS_MOST] = {0xFF, 0xFF, 0xFD, 0x00, DXL_ALL, 0, 0, DXL_WRITE_MANY, (uint8_t)to, (uint8_t)(to >> 8), (uint8_t)size, 0};
    int k = 12;
    for (int i = 0; i < n; i++) {
        p[k++] = (uint8_t)id[i];
        for (int j = 0; j < size; j++) p[k++] = (uint8_t)(value[i] >> (8 * j));
    }
    bus_put(b, p, dxl_close(p, k));
}

// Mode 3 is the one where a servo goes to a place inside one turn. The mode
// is kept when the power is off, so the driver doesn't change it: a servo in
// another mode counts as not there.
static bool dxl_fits(struct bus *b, int id) {
    uint8_t mode;
    return dxl_read(b, id, DXL_MODE, 1, &mode) && mode == 3;
}

static bool dxl_where(struct bus *b, int id, int *step) {
    uint8_t d[4];
    if (!dxl_read(b, id, DXL_PLACE, 4, d)) return false;
    *step = (int)((uint32_t)d[0] | (uint32_t)d[1] << 8 | (uint32_t)d[2] << 16 | (uint32_t)d[3] << 24);
    return true;
}

static void dxl_hold(struct bus *b, int id, int step) {
    int on = 1;
    dxl_write(b, DXL_GOAL, 4, &id, &step, 1);
    dxl_write(b, DXL_POWER, 1, &id, &on, 1);
}

static void dxl_go(struct bus *b, const int *id, const int *step, int n) { dxl_write(b, DXL_GOAL, 4, id, step, n); }

static const struct kind dxl = {"dxl", "DXL_PORT", "DXL_BAUD", DXL_BAUD, DXL_STEPS / 6.283185307179586, DXL_ZERO, 0, DXL_LAST, dxl_frame, dxl_answers, dxl_fits, dxl_where, dxl_hold, dxl_go};

bool dxl_angle(dxl_bus *bus, int id, double *out) { return bus_angle(&bus->bus, &dxl, bus->port, bus->baud, id, out); }

void dxl_speed(dxl_bus *bus, int id, double v) { bus_speed(&bus->bus, &dxl, bus->port, bus->baud, id, v); }
