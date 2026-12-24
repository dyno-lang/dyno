// Runtime for programs written in Dyno. It is included in every program.
#include <math.h>
#include <setjmp.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef char dy_unit;
typedef struct { char *p; int64_t len, cap; } dy_str; // cap 0: the text is part of the program

#define DY_LIT(s, n) ((dy_str){(char *)(s), (n), 0})
#define DY_COLD __attribute__((noinline, cold, noreturn))
#define DY_IF_NOT(c) if (__builtin_expect(!(c), 0))

static bool dy_testing, dy_virtual;
static double dy_virtual_now;
static jmp_buf dy_test_exit;
static int64_t dy_live; // blocks that are allocated right now

static DY_COLD void dy_stop(void) {
    if (dy_testing) longjmp(dy_test_exit, 1);
    exit(101);
}

static DY_COLD void dy_panic(const char *loc, const char *msg) {
    fflush(stdout);
    fprintf(stderr, "%s%s: %s\n", dy_testing ? "  " : "panic at ", loc, msg);
    dy_stop();
}

static DY_COLD void dy_panic_str(const char *loc, dy_str s) {
    fflush(stdout);
    fprintf(stderr, "%s%s: %.*s\n", dy_testing ? "  " : "panic at ", loc, (int)s.len, s.p);
    dy_stop();
}

// ---- memory ----

static void *dy_alloc(int64_t n, int64_t size) {
    if (n <= 0) return NULL;
    DY_IF_NOT(n <= INT64_MAX / (size ? size : 1)) dy_panic("memory", "the list is too large");
    void *p = malloc((size_t)(n * size) + !size);
    DY_IF_NOT(p) dy_panic("memory", "out of memory");
    dy_live++;
    return p;
}

static void *dy_zeroed(int64_t n, int64_t size) {
    if (n <= 0) return NULL;
    void *p = calloc((size_t)n, (size_t)size);
    DY_IF_NOT(p) dy_panic("memory", "out of memory");
    dy_live++;
    return p;
}

static void dy_free(void *p) {
    if (p) dy_live--;
    free(p);
}

static __attribute__((noinline)) void *dy_grow(void *p, int64_t *cap, int64_t size) {
    int64_t n = *cap ? *cap * 2 : 4;
    void *q = realloc(p, (size_t)(n * size) + !size);
    DY_IF_NOT(q) dy_panic("memory", "out of memory");
    if (!p) dy_live++;
    *cap = n;
    return q;
}

static DY_COLD void dy_bad_index(int64_t i, int64_t n, const char *loc) {
    char b[96];
    snprintf(b, sizeof b, "index %lld is outside a list of %lld", (long long)i, (long long)n);
    dy_panic(loc, b);
}

static inline int64_t dy_ix(int64_t i, int64_t n, const char *loc) {
    DY_IF_NOT((uint64_t)i < (uint64_t)n) dy_bad_index(i, n, loc);
    return i;
}

// ---- numbers ----

#ifdef DY_CHECKED
#define DY_ARITH(T, K, OP, name, sym) \
    static inline T dy_##name##_##K(T a, T b, const char *loc) { \
        T r; \
        DY_IF_NOT(!__builtin_##name##_overflow(a, b, &r)) dy_panic(loc, "the result of `" sym "` is too large for its type"); \
        return r; \
    }
#else
#define DY_ARITH(T, K, OP, name, sym) \
    static inline T dy_##name##_##K(T a, T b, const char *loc) { \
        (void)loc; \
        return (T)((uint64_t)a OP (uint64_t)b); \
    }
#endif

#define DY_ORDER(T, K) \
    static inline T dy_min_##K(T a, T b) { return b < a ? b : a; } \
    static inline T dy_max_##K(T a, T b) { return b > a ? b : a; } \
    static inline bool dy_inside_##K(T v, T lo, T hi) { return v >= lo && v <= hi; } \
    static inline T dy_clamp_##K(T v, T lo, T hi, const char *loc) { \
        DY_IF_NOT(v == v) dy_panic(loc, "this is not a number, so it can't be limited"); \
        return v < lo ? lo : v > hi ? hi : v; \
    } \
    static inline T dy_in_range_##K(T v, T lo, T hi, const char *loc) { \
        DY_IF_NOT(v >= lo && v <= hi) dy_panic(loc, "a value left its range"); \
        return v; \
    }

#define DY_INT(T, K, BITS, MIN) \
    DY_ARITH(T, K, +, add, "+") \
    DY_ARITH(T, K, -, sub, "-") \
    DY_ARITH(T, K, *, mul, "*") \
    DY_ORDER(T, K) \
    static inline T dy_div_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b != 0) dy_panic(loc, "division by zero"); \
        DY_IF_NOT(!(MIN != 0 && b == (T)-1 && a == (T)MIN)) dy_panic(loc, "the result of `/` is too large for its type"); \
        return (T)(a / b); \
    } \
    static inline T dy_rem_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b != 0) dy_panic(loc, "division by zero"); \
        if (MIN != 0 && b == (T)-1) return 0; \
        return (T)(a % b); \
    } \
    static inline T dy_shl_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b >= 0 && b < BITS) dy_panic(loc, "a shift is larger than the number"); \
        return (T)((uint64_t)a << b); \
    } \
    static inline T dy_shr_##K(T a, T b, const char *loc) { \
        DY_IF_NOT(b >= 0 && b < BITS) dy_panic(loc, "a shift is larger than the number"); \
        return (T)(a >> b); \
    }

DY_INT(int8_t, i8, 8, INT8_MIN)
DY_INT(int16_t, i16, 16, INT16_MIN)
DY_INT(int32_t, i32, 32, INT32_MIN)
DY_INT(int64_t, i64, 64, INT64_MIN)
DY_INT(uint8_t, u8, 8, 0)
DY_INT(uint16_t, u16, 16, 0)
DY_INT(uint32_t, u32, 32, 0)
DY_INT(uint64_t, u64, 64, 0)
DY_ORDER(double, f64)
DY_ORDER(float, f32)

static inline int64_t dy_fit_i(int64_t v, int64_t lo, uint64_t hi, const char *loc) {
    DY_IF_NOT(v >= lo && (v < 0 || (uint64_t)v <= hi)) dy_panic(loc, "this number doesn't fit in the new type");
    return v;
}
static inline uint64_t dy_fit_u(uint64_t v, uint64_t hi, const char *loc) {
    DY_IF_NOT(v <= hi) dy_panic(loc, "this number doesn't fit in the new type");
    return v;
}
static inline double dy_fit_f(double v, double lo, double hi, const char *loc) {
    DY_IF_NOT((v >= lo || v > lo - 1.0) && v < hi + 1.0) dy_panic(loc, "this number doesn't fit in the new type");
    return v;
}

// ---- text ----

static inline void dy_str_drop(dy_str *s) {
    if (s->cap) dy_free(s->p);
}

static dy_str dy_str_copy(const dy_str *s) {
    if (!s->cap) return *s;
    dy_str r = {dy_alloc(s->len + 1, 1), s->len, s->len + 1};
    memcpy(r.p, s->p, (size_t)s->len);
    return r;
}

static void dy_str_put(dy_str *b, const char *p, int64_t n) {
    if (n <= 0) return;
    if (b->len + n > b->cap) {
        int64_t cap = (b->len + n) * 2 + 16;
        char *q = dy_alloc(cap, 1);
        if (b->len) memcpy(q, b->p, (size_t)b->len);
        memcpy(q + b->len, p, (size_t)n); // p may point into the old text
        dy_str_drop(b);
        *b = (dy_str){q, b->len + n, cap};
        return;
    }
    memmove(b->p + b->len, p, (size_t)n);
    b->len += n;
}

static dy_str dy_str_join(dy_str a, dy_str b) {
    if (a.len + b.len == 0) return DY_LIT("", 0);
    dy_str r = {dy_alloc(a.len + b.len, 1), a.len + b.len, a.len + b.len};
    if (a.len) memcpy(r.p, a.p, (size_t)a.len);
    if (b.len) memcpy(r.p + a.len, b.p, (size_t)b.len);
    return r;
}

static dy_str dy_str_slice(dy_str s, int64_t a, int64_t b, const char *loc) {
    DY_IF_NOT(a >= 0 && a <= b && b <= s.len) dy_panic(loc, "this slice goes outside the text");
    dy_str r = {0};
    dy_str_put(&r, s.p + a, b - a);
    return r;
}

static inline bool dy_str_eq(dy_str a, dy_str b) {
    return a.len == b.len && (a.len == 0 || memcmp(a.p, b.p, (size_t)a.len) == 0);
}

static int dy_str_cmp(dy_str a, dy_str b) {
    int64_t n = a.len < b.len ? a.len : b.len;
    int c = n ? memcmp(a.p, b.p, (size_t)n) : 0;
    return c ? c : (a.len > b.len) - (a.len < b.len);
}

static void dy_print_str(dy_str s) {
    if (s.len) fwrite(s.p, 1, (size_t)s.len, stdout);
    putchar('\n');
}

static void dy_show_i(dy_str *b, int64_t v) {
    char t[32];
    dy_str_put(b, t, snprintf(t, sizeof t, "%lld", (long long)v));
}
static void dy_show_u(dy_str *b, uint64_t v) {
    char t[32];
    dy_str_put(b, t, snprintf(t, sizeof t, "%llu", (unsigned long long)v));
}
static void dy_show_bool(dy_str *b, bool v) { dy_str_put(b, v ? "true" : "false", v ? 4 : 5); }

// The shortest text that reads back as the same number.
static int dy_float_text(char *t, size_t n, double v, bool single) {
    int k = 0;
    for (int d = 1; d <= 17; d++) {
        k = snprintf(t, n, "%.*g", d, v);
        if (single ? strtof(t, NULL) == (float)v : strtod(t, NULL) == v) break;
    }
    double a = fabs(v);
    if (strchr(t, 'e') && a >= 1e-5 && a < 1e16) {
        for (int d = 0; d <= 22; d++) {
            k = snprintf(t, n, "%.*f", d, v);
            if (single ? strtof(t, NULL) == (float)v : strtod(t, NULL) == v) break;
        }
    }
    return k;
}
static void dy_show_float(dy_str *b, double v, bool single) {
    char t[64];
    int k = dy_float_text(t, sizeof t, v, single);
    dy_str_put(b, t, k);
    if (isfinite(v) && !strpbrk(t, ".e")) dy_str_put(b, ".0", 2);
}
static void dy_show_qty(dy_str *b, double v, const char *unit) {
    char t[64];
    dy_str_put(b, t, dy_float_text(t, sizeof t, v, false));
    dy_str_put(b, " ", 1);
    dy_str_put(b, unit, (int64_t)strlen(unit));
}
static void dy_show_quoted(dy_str *b, dy_str s) {
    dy_str_put(b, "\"", 1);
    dy_str_put(b, s.p, s.len);
    dy_str_put(b, "\"", 1);
}

// ---- time ----

// Tests run on a clock that only moves when the program looks at it or sleeps,
// so a test that waits an hour is over at once.
static double dy_now(void) {
    if (dy_virtual) return dy_virtual_now += 1e-6;
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (double)t.tv_sec + (double)t.tv_nsec * 1e-9;
}

static void dy_sleep(double d) {
    if (!(d > 0)) return;
    if (dy_virtual) {
        dy_virtual_now += d;
        return;
    }
    fflush(stdout);
    if (d > 1e9) d = 1e9;
    struct timespec t = {(time_t)d, (long)((d - (double)(time_t)d) * 1e9)};
    while (nanosleep(&t, &t) != 0) {}
}

// ---- tests ----

static DY_COLD void dy_assert_fail(const char *loc, const char *text, dy_str *a, dy_str *b) {
    fflush(stdout);
    fprintf(stderr, "%s%s: assert %s\n", dy_testing ? "  " : "panic at ", loc, text);
    if (a) fprintf(stderr, "    left:  %.*s\n    right: %.*s\n", (int)a->len, a->p, (int)b->len, b->p);
    dy_stop();
}

typedef struct { const char *name; dy_unit (*run)(void); } dy_test;

static int dy_run_tests(const dy_test *t, int n) {
    static volatile int failed;
    static volatile int i;
    dy_testing = dy_virtual = true;
    for (i = 0; i < n; i++) {
        dy_live = 0;
        dy_virtual_now = 0;
        if (setjmp(dy_test_exit) == 0) {
            t[i].run();
            if (dy_live != 0) {
                fprintf(stderr, "  %lld blocks of memory were not freed\n", (long long)dy_live);
                longjmp(dy_test_exit, 1);
            }
            printf("ok    %s\n", t[i].name);
        } else {
            printf("FAIL  %s\n", t[i].name);
            failed++;
        }
        fflush(stdout);
    }
    printf("\n%d passed, %d failed\n", n - failed, failed);
    return failed != 0;
}

static int dy_finish(void) {
    fflush(stdout);
    if (getenv("DYNO_LEAKS") && dy_live != 0) {
        fprintf(stderr, "%lld blocks of memory were not freed\n", (long long)dy_live);
        return 99;
    }
    return 0;
}
