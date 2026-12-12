BITS 32
section .text
global startup_clock_deadline

; timing::initialize samples QPC and RDTSC together. It divides by the
; actual elapsed QPC time. Only the stopping threshold changes here.
; EAX points to TLS, [esp+18h] holds the starting 64-bit QPC value.
startup_clock_deadline:
    mov ecx, [eax+8]
    mov eax, [eax+0ch]
    shrd ecx, eax, 5
    shr eax, 5
    ; One tick beyond 1/32 s rounded down, including on slow counters.
    stc
    adc ecx, [esp+18h]
    adc eax, [esp+1ch]
    jmp 0xe5836
