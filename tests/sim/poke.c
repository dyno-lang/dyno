#include <signal.h>

void interrupt(void) { raise(SIGINT); }
