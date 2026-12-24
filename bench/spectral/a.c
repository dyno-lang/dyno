#include <math.h>
#include <stdio.h>
#include <stdlib.h>

static double a(int i, int j) { return 1.0 / ((i + j) * (i + j + 1) / 2 + i + 1); }

static void times(const double *v, double *out, int n, int flip) {
    for (int i = 0; i < n; i++) {
        double s = 0;
        for (int j = 0; j < n; j++) s += (flip ? a(j, i) : a(i, j)) * v[j];
        out[i] = s;
    }
}

int main(void) {
    int n = 2500;
    double *u = malloc(n * sizeof *u), *v = malloc(n * sizeof *v), *t = malloc(n * sizeof *t);
    for (int i = 0; i < n; i++) u[i] = 1;
    for (int k = 0; k < 10; k++) {
        times(u, t, n, 0), times(t, v, n, 1);
        times(v, t, n, 0), times(t, u, n, 1);
    }
    double uv = 0, vv = 0;
    for (int i = 0; i < n; i++) uv += u[i] * v[i], vv += v[i] * v[i];
    printf("%lld\n", (long long)(sqrt(uv / vv) * 1e9));
    free(u), free(v), free(t);
}
