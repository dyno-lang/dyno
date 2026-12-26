// As much of a websocket as rosbridge needs, for the C side of a program that
// reaches Pincer1 through it.
//
// PINCER_URL says where the robot is: ws://, its address and the port of
// rosbridge. There is no default on purpose.
#include <netdb.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <unistd.h>

static int sock = -1;
static pthread_mutex_t writing = PTHREAD_MUTEX_INITIALIZER;

static void give_up(const char *why) {
    fprintf(stderr, "pincer1: %s\n", why);
    exit(2);
}

static bool put(const void *p, size_t n) {
    const char *c = p;
    while (n) {
        ssize_t k = send(sock, c, n, 0);
        if (k <= 0) return false;
        c += k;
        n -= (size_t)k;
    }
    return true;
}

static bool take(void *p, size_t n) {
    char *c = p;
    while (n) {
        ssize_t k = recv(sock, c, n, 0);
        if (k <= 0) return false;
        c += k;
        n -= (size_t)k;
    }
    return true;
}

// one frame from this side: masked, as a client has to
static bool frame(int kind, const char *text, size_t n) {
    unsigned char head[14], mask[4] = {0x3a, 0x91, 0x5c, 0x07};
    size_t h = 0;
    static char out[4096];
    if (n > sizeof out) return false;
    head[h++] = 0x80 | kind;
    if (n < 126) {
        head[h++] = 0x80 | (unsigned char)n;
    } else {
        head[h++] = 0x80 | 126;
        head[h++] = (unsigned char)(n >> 8);
        head[h++] = (unsigned char)n;
    }
    memcpy(head + h, mask, 4);
    h += 4;
    pthread_mutex_lock(&writing);
    for (size_t i = 0; i < n; i++) out[i] = text[i] ^ mask[i % 4];
    bool ok = put(head, h) && put(out, n);
    pthread_mutex_unlock(&writing);
    return ok;
}

static bool say(const char *json) { return frame(1, json, strlen(json)); }

// the next whole text message, or NULL when the link is gone
static char *hear(void) {
    static char *text;
    static size_t room;
    size_t have = 0;
    for (;;) {
        unsigned char h[2], more[8];
        if (!take(h, 2)) return NULL;
        uint64_t n = h[1] & 0x7f;
        if (n == 126) {
            if (!take(more, 2)) return NULL;
            n = (uint64_t)more[0] << 8 | more[1];
        } else if (n == 127) {
            if (!take(more, 8)) return NULL;
            n = 0;
            for (int i = 0; i < 8; i++) n = n << 8 | more[i];
        }
        if (n > 64u << 20) return NULL;
        if (have + n + 1 > room) {
            room = (have + n + 1) * 2;
            text = realloc(text, room);
            if (!text) return NULL;
        }
        if (!take(text + have, n)) return NULL;
        int kind = h[0] & 0x0f;
        if (kind == 9) { // a ping wants its own words back
            frame(10, text + have, n < 125 ? n : 125);
            continue;
        }
        if (kind == 8) return NULL;
        if (kind == 10) continue;
        have += n;
        if (h[0] & 0x80) {
            text[have] = 0;
            return text;
        }
    }
}

static void open_link(void) {
    const char *url = getenv("PINCER_URL");
    char host[200], port[16] = "9090", ask[600], got[2048];
    if (!url || strncmp(url, "ws://", 5)) give_up("say where the robot is: PINCER_URL=ws://ROBOT:9090");
    snprintf(host, sizeof host, "%s", url + 5);
    host[strcspn(host, "/")] = 0;
    char *colon = strrchr(host, ':');
    if (colon) {
        snprintf(port, sizeof port, "%s", colon + 1);
        *colon = 0;
    }
    struct addrinfo want = {.ai_socktype = SOCK_STREAM}, *found;
    if (getaddrinfo(host, port, &want, &found)) give_up("can't find the robot's address");
    sock = socket(found->ai_family, found->ai_socktype, found->ai_protocol);
    struct timeval soon = {2, 0};
    setsockopt(sock, SOL_SOCKET, SO_SNDTIMEO, &soon, sizeof soon);
    setsockopt(sock, SOL_SOCKET, SO_RCVTIMEO, &soon, sizeof soon);
    if (sock < 0 || connect(sock, found->ai_addr, found->ai_addrlen)) give_up("nothing answers at PINCER_URL. Is the robot on, and rosbridge running?");
    freeaddrinfo(found);
    int n = snprintf(ask, sizeof ask, "GET / HTTP/1.1\r\nHost: %s:%s\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ZHlub3BpbmNlcjFkeW5vcA==\r\nSec-WebSocket-Version: 13\r\n\r\n", host, port);
    if (!put(ask, (size_t)n)) give_up("the robot hung up");
    size_t have = 0;
    while (have < sizeof got - 1 && !(have >= 4 && !memcmp(got + have - 4, "\r\n\r\n", 4))) {
        if (!take(got + have, 1)) give_up("the robot didn't answer like rosbridge");
        have++;
    }
    got[have] = 0;
    if (!strstr(got, " 101 ")) give_up("the robot didn't answer like rosbridge");
    struct timeval never = {0, 0};
    setsockopt(sock, SOL_SOCKET, SO_RCVTIMEO, &never, sizeof never);
}
