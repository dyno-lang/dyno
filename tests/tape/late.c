#include <signal.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/uio.h>

void drive(double v) { (void)v; }
int64_t count(int64_t i) { return i; }

bool range_ahead(double *out) {
    *out = 2;
    return true;
}

// The program writes its recording with this one. The third part of it is
// followed by the signal, before the caller has heard that it was written.
long write(int fd, const void *p, unsigned long n) {
    static int parts;
    struct iovec v = {(void *)p, n};
    long r = writev(fd, &v, 1);
    if (fd > 2 && ++parts == 3) raise(strcmp(getenv("AT"), "QUIT") == 0 ? SIGQUIT : SIGTSTP);
    return r;
}
