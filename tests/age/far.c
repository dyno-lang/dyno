#include <stdbool.h>

void dyno_taken(double seconds_ago);

// the first reading is 200 ms old when it comes, the others 700 ms
bool range_ahead(double *out) {
    static int n;
    *out = 2.0 + n;
    dyno_taken(n++ == 0 ? 0.2 : 0.7);
    return true;
}
