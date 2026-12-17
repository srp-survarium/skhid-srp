; Patch 405: a world's field writers append a field without their frame
; (rust/patches/src/serialize_writers.toml's `code` hooks).
;
; buffer_writer::w<unsigned int> (0x1F48A0), w<float> (0x804E0), w<bool>
; (0x80FA0) and w<unsigned char> (0x1F3DE0), 336 call sites, take EAX the
; value's address, the writer and four names for the hash-mismatch dump on
; the stack, and `ret 14h`. Each aligns a 64-byte frame, saves three
; registers, records the field for the dump when 0x1F1D32C
; (-debug_hash_mismatch) and 0x1F1D32D are both set, calls
; mutable_buffer::resize (0x7AB30) with the size plus its width, stores the
; value at the old size, and logs it when 0x1F1D32E is set (the game never
; sets it). Within the capacity resize only sets the size; past it, it grows
; the buffer.
;
; Here, with 0x1F1D32C and 0x1F1D32E clear and the new size within the
; capacity: the same reads and writes of the writer, its buffer and the
; value, in the stock's order, and EAX, ECX, EDX and the flags as the stock
; leaves them (the data, the value as stored, the writer; its last cmp). Any
; other state runs the stock function from its prologue.
; check_serialize_writers_026g.py runs both on the same states.
BITS 32
section .text

DEBUG_BYTES     equ 0x1F1D32C   ; +0 the dump (-debug_hash_mismatch), +2 the field log
WRITER_BUFFER   equ 0x14        ; buffer_writer: its mutable_buffer
BUFFER_DATA     equ 4           ; mutable_buffer: allocator, data, capacity, size
BUFFER_CAPACITY equ 8
BUFFER_SIZE     equ 0xC

; ECX the writer's buffer and EDX its size plus %1 (resize's argument, which
; wraps as the stock's lea does), within its capacity; else the stock's way.
%macro ROOM 1
    test dword [DEBUG_BYTES], 0x00FF00FF
    jnz .stock
    mov edx, [esp + 4]
    mov ecx, [edx + WRITER_BUFFER]
    mov edx, [ecx + BUFFER_SIZE]
    add edx, %1
    cmp edx, [ecx + BUFFER_CAPACITY]
    ja .stock
%endmacro

; ECX the buffer's data, through the writer again as the stock reads it
; after resize.
%macro DATA 0
    mov ecx, [esp + 4]
    mov ecx, [ecx + WRITER_BUFFER]
    mov ecx, [ecx + BUFFER_DATA]
%endmacro

%macro RETURN 1
    mov edx, [esp + 4]                  ; EDX the writer
    cmp byte [DEBUG_BYTES + 2], 0       ; the stock's last flags
    ret 0x14
.stock:
    push ebp                            ; the six bytes the hook replaced
    mov ebp, esp
    and esp, -0x40
    jmp %1 + 6
%endmacro

; Four bytes: EAX the data and ECX the value, as the stock leaves them.
%macro DWORD_WRITER 2
align 16
global %1
%1:
    ROOM 4
    mov [ecx + BUFFER_SIZE], edx
    DATA
    mov eax, [eax]                      ; after the size, as the stock reads it
    mov [ecx + edx - 4], eax            ; at the old size
    xchg eax, ecx
    RETURN %2
%endmacro

DWORD_WRITER serialize_write_u32, 0x1F48A0
DWORD_WRITER serialize_write_float, 0x804E0

; A byte: EAX the data, ECX the new size with the byte stored in its low
; byte (the stock's `lea ecx,[esi+1]`, then `mov cl,...`).
align 16
global serialize_write_u8
serialize_write_u8:
    ROOM 1
    mov [ecx + BUFFER_SIZE], edx
    mov al, [eax]                       ; after the size, as the stock reads it
    DATA
    mov [ecx + edx - 1], al
    mov dl, al
    mov eax, ecx
    mov ecx, edx
    RETURN 0x1F3DE0

; A bool, stored 00 or FF.
align 16
global serialize_write_bool
serialize_write_bool:
    ROOM 1
    mov al, [eax]                       ; before the size, as the stock reads it
    neg al
    sbb al, al
    mov [ecx + BUFFER_SIZE], edx
    DATA
    mov [ecx + edx - 1], al
    mov dl, al
    mov eax, ecx
    mov ecx, edx
    RETURN 0x80FA0
