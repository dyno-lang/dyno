// The made-up pump that goes into the shared library of pump.dy, for host.py.
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

static bool lid = true, blind = false;

bool lid_closed(void) { return lid; }
bool level(double *out) { *out = 0.10; return !blind; }
void set_pump(int64_t power) { printf("pump %d\n", (int)power); fflush(stdout); }
void set_light(bool on) { printf("light %d\n", (int)on); fflush(stdout); }

// what the test does to it
void open_lid(void) { lid = false; }
void go_blind(void) { blind = true; }
