; Patch 298: the particle emitter's bounds grown without a branch per axis,
; the same floats (rust/patches/src/particle_bounds.toml's `code` hook).
;
; particle_emitter_instance::tick (0x35EEB0), for each live particle after
; its position is worked out (EDI the particle, EBX the emitter instance),
; grows the instance's box (+14Ch min xyz, +158h max xyz) by five points
; (0x36015A..0x3606C5): the particle's render position P (+14h), P + s,
; P - s, P + s and P - s again, s half its size's x (+74h times 0.5,
; 0x927A44). For each point, axis by axis: min = the point unless it is
; greater than min (`comiss point, min / jbe`), max = the point unless max
; is greater (`comiss max, point / jbe`), each axis through a store to the
; stack and the three read back as a qword and a dword: 30 branches and
; ten reads of two stores that cannot be forwarded, every particle, every
; frame.
;
; The same here, an axis a lane: minps min, point is min < point ? min :
; point, the point when they are equal or either is NaN, as the game's
; branch takes it; maxps max, point the same for max; P + s and P - s as
; addps / subps (each lane the scalar's operation, with the MXCSR's FTZ or
; DAZ too), the points in the game's order. The stack's temporaries, the
; game's alone, are read by nothing after the block (the loop writes them
; before any read); EAX, ECX, EDX, XMM0..4 and XMM6 are written before
; being read after it, and XMM5 (the time delta, read at 0x360723) is
; kept, as are EBX ESI EDI EBP. check_particle_bounds_026g.py runs both on
; the same particles and boxes.
bits 32
section .text

%define BOUNDS_DONE 0x3606C5    ; the tick past the block (the actions' second loop)
%define HALF 0x927A44           ; 0.5

global particle_bounds
particle_bounds:                ; the jump from 0x36015A: EDI the particle, EBX the emitter instance
    movss xmm0, [edi + 0x74]    ; size.x
    mulss xmm0, [HALF]          ; s
    shufps xmm0, xmm0, 0
    movq xmm1, [edi + 0x14]     ; P.x, P.y
    movss xmm2, [edi + 0x1C]    ; P.z
    movlhps xmm1, xmm2          ; P
    movq xmm3, [ebx + 0x14C]
    movss xmm4, [ebx + 0x154]
    movlhps xmm3, xmm4          ; min
    movq xmm4, [ebx + 0x158]
    movss xmm6, [ebx + 0x160]
    movlhps xmm4, xmm6          ; max
    minps xmm3, xmm1            ; P
    maxps xmm4, xmm1
    movaps xmm2, xmm1
    addps xmm2, xmm0            ; P + s
    subps xmm1, xmm0            ; P - s
    minps xmm3, xmm2
    maxps xmm4, xmm2
    minps xmm3, xmm1
    maxps xmm4, xmm1
    minps xmm3, xmm2            ; P + s and P - s again, as the game's
    maxps xmm4, xmm2
    minps xmm3, xmm1
    maxps xmm4, xmm1
    movq [ebx + 0x14C], xmm3
    movhlps xmm3, xmm3
    movss [ebx + 0x154], xmm3
    movq [ebx + 0x158], xmm4
    movhlps xmm4, xmm4
    movss [ebx + 0x160], xmm4
    jmp BOUNDS_DONE
