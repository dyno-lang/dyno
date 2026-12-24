#include <stdio.h>
#include <stdlib.h>

typedef struct {
    double *x, *y, *z, *vx, *vy, *vz;
    double *mass, *radius, *charge, *heat, *age, *spin;
} Particles;

static double *column(int n) { return malloc(n * sizeof(double)); }

static void step(double *restrict y, double *restrict vy, int n, double dt) {
    for (int i = 0; i < n; i++) {
        vy[i] -= 9.81 * dt;
        y[i] += vy[i] * dt;
    }
}

int main(void) {
    int n = 1000000;
    Particles p = {column(n), column(n), column(n), column(n), column(n), column(n),
                   column(n), column(n), column(n), column(n), column(n), column(n)};
    for (int i = 0; i < n; i++) {
        double k = i;
        p.x[i] = k, p.y[i] = k, p.z[i] = k, p.vx[i] = 1, p.vy[i] = k * 0.5, p.vz[i] = 2;
        p.mass[i] = 1, p.radius[i] = 1, p.charge[i] = 0, p.heat[i] = 20, p.age[i] = 0, p.spin[i] = 0;
    }
    for (int s = 0; s < 100; s++) step(p.y, p.vy, n, 0.01);
    double sum = 0;
    for (int i = 0; i < n; i++) sum += p.y[i];
    // read one whole particle, so that no field can be optimised away
    int q = n / 2;
    sum += p.x[q] + p.y[q] + p.z[q] + p.vx[q] + p.vy[q] + p.vz[q] + p.mass[q] + p.radius[q] + p.charge[q] + p.heat[q] + p.age[q] + p.spin[q];
    printf("%lld\n", (long long)sum);
}
