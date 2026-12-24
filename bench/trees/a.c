#include <stdio.h>
#include <stdlib.h>

typedef struct Tree { struct Tree *left, *right; } Tree;

static Tree *make(int depth) {
    Tree *t = malloc(sizeof *t);
    t->left = depth ? make(depth - 1) : NULL;
    t->right = depth ? make(depth - 1) : NULL;
    return t;
}
static int count(const Tree *t) { return t->left ? 1 + count(t->left) + count(t->right) : 1; }
static void drop(Tree *t) {
    if (t->left) drop(t->left), drop(t->right);
    free(t);
}

int main(void) {
    long long total = 0;
    for (int i = 0; i < 400; i++) {
        Tree *t = make(14);
        total += count(t);
        drop(t);
    }
    printf("%lld\n", total);
}
