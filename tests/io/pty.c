// The other end of a serial port for the tests: a pseudo-terminal. It prints
// the path of the port, and then it is the device until its input closes.
//
//   pty        sends back what it gets, and answers a `!` with 300 bytes at once
//   pty deaf   reads nothing
//   pty gone   is unplugged at the first byte
#define _XOPEN_SOURCE 600
#define _DARWIN_C_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/select.h>
#include <unistd.h>

static void all(int fd, const char *p, long n) {
    while (n > 0) {
        long k = write(fd, p, (size_t)n);
        if (k > 0) {
            p += k;
            n -= k;
        } else if (errno != EINTR && errno != EAGAIN) {
            return;
        }
    }
}

int main(int argc, char **argv) {
    const char *how = argc > 1 ? argv[1] : "";
    int master = posix_openpt(O_RDWR | O_NOCTTY);
    if (master < 0 || grantpt(master) != 0 || unlockpt(master) != 0) {
        perror("no pseudo-terminal");
        return 1;
    }
    const char *path = ptsname(master);
    // open here too, so that the port stays between two programs that open it
    int slave = path ? open(path, O_RDWR | O_NOCTTY) : -1;
    if (slave < 0) {
        perror("no port");
        return 1;
    }
    printf("%s\n", path);
    fflush(stdout);
    for (;;) {
        char b[4096];
        fd_set set;
        FD_ZERO(&set);
        FD_SET(0, &set);
        if (master >= 0 && strcmp(how, "deaf") != 0) FD_SET(master, &set);
        if (select((master > 0 ? master : 0) + 1, &set, NULL, NULL, NULL) < 0) continue;
        if (FD_ISSET(0, &set) && read(0, b, sizeof b) <= 0) return 0;
        if (master < 0 || !FD_ISSET(master, &set)) continue;
        long n = read(master, b, sizeof b);
        if (n < 0 && errno != EINTR && errno != EAGAIN) return 1;
        if (n <= 0) continue;
        if (!strcmp(how, "gone")) {
            close(slave);
            close(master);
            master = -1;
        } else if (memchr(b, '!', (size_t)n)) {
            char burst[300];
            memset(burst, 'n', sizeof burst);
            all(master, burst, sizeof burst);
        } else {
            all(master, b, n);
        }
    }
}
