#include <stdio.h>
#include <stdlib.h>

typedef struct {
    double x, y, z, vx, vy, vz;
    double mass, radius, charge, heat, age, spin;
} Particle;

int main(void) {
    int n = 1000000;
    Particle *ps = malloc(n * sizeof *ps);
    for (int i = 0; i < n; i++) {
        double k = i;
        ps[i] = (Particle){k, k, k, 1, k * 0.5, 2, 1, 1, 0, 20, 0, 0};
    }
    double dt = 0.01;
    for (int step = 0; step < 100; step++) {
        for (int i = 0; i < n; i++) {
            ps[i].vy -= 9.81 * dt;
            ps[i].y += ps[i].vy * dt;
        }
    }
    double sum = 0;
    for (int i = 0; i < n; i++) sum += ps[i].y;
    // read one whole particle, so that no field can be optimised away
    Particle q = ps[n / 2];
    sum += q.x + q.y + q.z + q.vx + q.vy + q.vz + q.mass + q.radius + q.charge + q.heat + q.age + q.spin;
    printf("%lld\n", (long long)sum);
    free(ps);
}
