// Firmware for the tests on a real kind of chip: a Cortex-M3, on the board
// `mps2-an385` as QEMU plays it. PROGRAM is the `main` of the Dyno program.
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#define REG(at) (*(volatile uint32_t *)(at))
#define UART_DATA REG(0x40004000)
#define UART_STATE REG(0x40004004)
#define UART_CTRL REG(0x40004008)
#define UART_BAUD REG(0x40004010)
#define TIMER_CTRL REG(0xE000E010)
#define TIMER_LOAD REG(0xE000E014)
#define TIMER_NOW REG(0xE000E018)
#define CLOCK 25000000u // ticks of the chip in a second

extern char bss_start[], bss_end[], heap_start[], heap_end[], stack_low[], stack_top[];
void PROGRAM(void);
void dyno_tick(void);
void dyno_stack(void *lowest);

static volatile uint32_t ms;

double dyno_now(void) {
    uint32_t a, left;
    do { // again if the interrupt came in between
        a = ms;
        left = TIMER_NOW;
    } while (a != ms);
    return a * 1e-3 + (double)(CLOCK / 1000 - 1 - left) / CLOCK;
}

void dyno_sleep(double seconds) {
    for (double end = dyno_now() + seconds; dyno_now() < end;) __asm__ volatile("wfi");
}

void dyno_write(const char *text, int n) {
    for (int i = 0; i < n; i++) {
        while (UART_STATE & 1) {}
        UART_DATA = (uint8_t)text[i];
    }
}

// Tells QEMU to end, with a code as a process has one.
static void leave(uint32_t code) {
    uint32_t why[2] = {0x20026, code};
    register uint32_t r0 __asm__("r0") = 0x20;
    register uint32_t *r1 __asm__("r1") = why;
    __asm__ volatile("bkpt 0xab" : : "r"(r0), "r"(r1) : "memory");
    for (;;) {}
}

void dyno_halt(void) { leave(101); }

// `printf` of the C code for the motors ends up here.
int _write(int file, const char *text, int n) {
    (void)file;
    dyno_write(text, n);
    return n;
}

void *_sbrk(ptrdiff_t n) {
    static char *top = heap_start;
    if (n > heap_end - top) return (void *)-1;
    top += n;
    return top - n;
}

static void every_ms(void) {
    ms++;
#ifndef NO_TICK
    dyno_tick();
#endif
}

static void fault(void) {
    dyno_write("the chip crashed\n", 17);
    leave(102);
}

void reset(void) {
    for (char *p = bss_start; p < bss_end; p++) *p = 0;
    UART_BAUD = 16;
    UART_CTRL = 1;
    TIMER_LOAD = CLOCK / 1000 - 1;
    TIMER_NOW = 0;
    TIMER_CTRL = 7;
    setvbuf(stdout, NULL, _IONBF, 0);
    dyno_stack(stack_low + 8192); // `printf` in the motor functions needs that much
    PROGRAM();
    leave(0);
}

__attribute__((section(".vectors"), used)) static void (*const vectors[16])(void) = {
    (void (*)(void))stack_top, reset, fault, fault, fault, fault, fault, 0, 0, 0, 0, fault, fault, 0, fault, every_ms,
};
