/* The board has 4 MB for the program, 4 MB for the stack and 16 MB for the heap. */
ENTRY(reset)
MEMORY {
    program (rwx) : ORIGIN = 0x00000000, LENGTH = 4M
}
SECTIONS {
    .text : { KEEP(*(.vectors)) *(.text*) *(.rodata*) } > program
    .ARM.exidx : { *(.ARM.exidx*) *(.ARM.extab*) } > program
    .data : { *(.data*) } > program
    .bss : { bss_start = .; *(.bss*) *(COMMON) bss_end = .; } > program
    stack_low = 0x20000000;
    stack_top = 0x20400000;
    heap_start = 0x21000000;
    heap_end = 0x22000000;
}
