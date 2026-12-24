#include <stdio.h>
#include <stdlib.h>

static void times(const double *a, const double *b, double *c, int n) {
    for (int i = 0; i < n; i++)
        for (int k = 0; k < n; k++) {
            double x = a[i * n + k];
            for (int j = 0; j < n; j++) c[i * n + j] += x * b[k * n + j];
        }
}

int main(void) {
    int n = 900;
    double *a = malloc(n * n * sizeof *a), *b = malloc(n * n * sizeof *b), *c = calloc(n * n, sizeof *c);
    for (int i = 0; i < n * n; i++) a[i] = i % 7, b[i] = i % 5;
    times(a, b, c, n);
    double t = 0;
    for (int i = 0; i < n; i++) t += c[i * n + i];
    printf("%lld\n", (long long)t);
    free(a), free(b), free(c);
}
