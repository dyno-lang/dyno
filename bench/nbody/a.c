#include <math.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct { double x, y, z, vx, vy, vz, mass; } Body;

static void advance(Body *b, int n, double dt) {
    for (int i = 0; i < n; i++) {
        for (int j = i + 1; j < n; j++) {
            double dx = b[i].x - b[j].x, dy = b[i].y - b[j].y, dz = b[i].z - b[j].z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * sqrt(d2));
            b[i].vx -= dx * b[j].mass * mag;
            b[i].vy -= dy * b[j].mass * mag;
            b[i].vz -= dz * b[j].mass * mag;
            b[j].vx += dx * b[i].mass * mag;
            b[j].vy += dy * b[i].mass * mag;
            b[j].vz += dz * b[i].mass * mag;
        }
    }
    for (int i = 0; i < n; i++) {
        b[i].x += dt * b[i].vx;
        b[i].y += dt * b[i].vy;
        b[i].z += dt * b[i].vz;
    }
}

static double energy(const Body *b, int n) {
    double e = 0;
    for (int i = 0; i < n; i++) {
        e += 0.5 * b[i].mass * (b[i].vx * b[i].vx + b[i].vy * b[i].vy + b[i].vz * b[i].vz);
        for (int j = i + 1; j < n; j++) {
            double dx = b[i].x - b[j].x, dy = b[i].y - b[j].y, dz = b[i].z - b[j].z;
            e -= b[i].mass * b[j].mass / sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    return e;
}

int main(void) {
    int n = 5;
    Body *b = malloc(n * sizeof *b);
    b[0] = (Body){0, 0, 0, 0, 0, 0, 39.47};
    b[1] = (Body){4.84, -1.16, -0.1, 0.6, 2.81, -0.02, 0.037};
    b[2] = (Body){8.34, 4.12, -0.4, -1.01, 1.82, 0.008, 0.011};
    b[3] = (Body){12.89, -15.11, -0.22, 1.08, 0.86, -0.01, 0.0017};
    b[4] = (Body){15.37, -25.9, 0.179, 0.979, 0.594, -0.034, 0.002};
    for (int i = 0; i < 5000000; i++) advance(b, n, 0.01);
    printf("%lld\n", (long long)(energy(b, n) * 1e6));
    free(b);
}
