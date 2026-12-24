#include <stdio.h>

int main(void) {
    enum { N = 10 };
    int perm1[N], perm[N], count[N];
    int best = 0, sum = 0, sign = 1, r = N;
    for (int i = 0; i < N; i++) perm1[i] = i;
    for (;;) {
        while (r != 1) count[r - 1] = r, r--;
        for (int i = 0; i < N; i++) perm[i] = perm1[i];
        int flips = 0, k;
        while ((k = perm[0]) != 0) {
            for (int i = 0, j = k; i < j; i++, j--) {
                int t = perm[i];
                perm[i] = perm[j], perm[j] = t;
            }
            flips++;
        }
        if (flips > best) best = flips;
        sum += sign * flips;
        sign = -sign;
        for (;;) {
            if (r == N) {
                printf("%d %d\n", sum, best);
                return 0;
            }
            int first = perm1[0];
            for (int i = 0; i < r; i++) perm1[i] = perm1[i + 1];
            perm1[r] = first;
            if (--count[r] > 0) break;
            r++;
        }
    }
}
