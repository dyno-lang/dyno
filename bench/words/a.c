#include <stdio.h>
#include <stdlib.h>

int main(void) {
    const char *part = "the quick brown fox\njumps over  the lazy dog\n";
    char *text = NULL;
    size_t len = 0, cap = 0;
    for (int i = 0; i < 2000000; i++)
        for (const char *p = part; *p; p++) {
            if (len == cap) text = realloc(text, cap = cap ? cap * 2 : 64);
            text[len++] = *p;
        }
    long words = 0, lines = 0;
    for (int round = 0; round < 5; round++) {
        int in = 0;
        for (size_t i = 0; i < len; i++) {
            char c = text[i];
            if (c == '\n') lines++;
            if (c == ' ' || c == '\n') in = 0;
            else if (!in) in = 1, words++;
        }
    }
    printf("%ld %ld\n", words, lines);
    free(text);
}
