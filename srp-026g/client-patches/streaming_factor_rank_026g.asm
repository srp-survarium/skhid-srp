; Patch 357: the streaming factor's ratio found without sorting them all (README).
;
; calculate_streaming_texture_factor (0x1C83B0), on every static surface and
; skinned model loaded, takes one ratio a triangle and returns the one at rank
; floor(3n/4) of their ascending order, which it finds by sorting them all
; (std::sort: 0x1C8F60, 0x1C9040). Here select_streaming_factor
; (streaming_factor_rank_026g.c) puts that ratio in its place by selection when
; every ratio is +0 or a positive normal float, whose order is their words';
; anything else, fewer than 24 ratios or more than 2^22, takes the game's sort.
BITS 32
section .text
global streaming_factor_rank
extern select_streaming_factor

; ECX..EDX span the filled triangle ratios, ESI is their nonzero count.
; The original stack-local array is discarded immediately after the return.
streaming_factor_rank:
    push ecx
    push edx
    push esi
    push ecx
    call select_streaming_factor
    add esp, 8
    pop edx
    pop ecx
    test eax, eax
    jnz .selected
    mov eax, esi
    xor edi, edi
    cmp eax, 1
    jmp 0x1c85b4               ; original depth calculation and both sorts
.selected:
    jmp 0x1c85e4               ; original x87 rank, MOVSS result and epilogue
