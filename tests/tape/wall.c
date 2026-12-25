// The cart of tests/tape/wall.dy: the wall comes nearer, and after a quarter of
// a second the range sensor says nothing more.
#include <stdbool.h>

static int asked;

bool range_ahead(double *out) {
    asked++;
    if (asked > 50 || asked % 2 == 0) return false;
    *out = 1.0;
    return true;
}

bool lid_closed(void) { return true; }

void drive(double v) { (void)v; }
