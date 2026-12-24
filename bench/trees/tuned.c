#include <stdio.h>
#include <stdlib.h>

typedef struct Tree { struct Tree *left, *right; } Tree;

static Tree *pool;
static size_t used;

static Tree *make(int depth) {
    Tree *t = &pool[used++];
    t->left = depth ? make(depth - 1) : NULL;
    t->right = depth ? make(depth - 1) : NULL;
    return t;
}
static int count(const Tree *t) { return t->left ? 1 + count(t->left) + count(t->right) : 1; }

int main(void) {
    long long total = 0;
    pool = malloc((1 << 15) * sizeof *pool);
    for (int i = 0; i < 400; i++) {
        used = 0;
        total += count(make(14));
    }
    printf("%lld\n", total);
}
