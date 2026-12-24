#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>

int main(void) {
    long n = 50000000, found = 0;
    bool *gone = calloc(n + 1, 1);
    for (long i = 2; i * i <= n; i++) {
        if (gone[i]) continue;
        for (long j = i * i; j <= n; j += i) gone[j] = true;
    }
    for (long i = 2; i <= n; i++) found += !gone[i];
    printf("%ld\n", found);
    free(gone);
}
