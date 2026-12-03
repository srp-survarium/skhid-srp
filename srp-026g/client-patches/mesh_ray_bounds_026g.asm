; Patch 262. btQuantizedBvh::walkStacklessQuantizedTreeAgainstRay has
; accepted a node's quantized box. Expand its two corners for the ray's
; scalar slab test at 0xC3676. Only the node expansion changes.
bits 32
section .text

; Three floats, including an input that ends at a page boundary. Duplicate Z
; in the unused lane so padding cannot raise a floating-point exception.
%macro LOAD_XYZZ 2
    movlps %1, [%2]
    movhps %1, [%2 + 4]
    shufps %1, %1, 0xf4
%endmacro

global mesh_ray_bounds
mesh_ray_bounds:
    ; Six u16 coordinates followed by a four-byte leaf or escape index.
    movq xmm1, [esi]
    movq xmm2, [esi + 6]
    pxor xmm6, xmm6
    punpcklwd xmm1, xmm6
    punpcklwd xmm2, xmm6
    cvtdq2ps xmm1, xmm1
    cvtdq2ps xmm2, xmm2
    shufps xmm1, xmm1, 0xa4
    shufps xmm2, xmm2, 0xa4

    ; Keep the stock operations and their operand order per axis, including
    ; the rounded reciprocal and the addition with the tree origin on the left.
    movups xmm3, [edi + 0x30]           ; the BVH's quantization vector
    shufps xmm3, xmm3, 0xa4
    movaps xmm4, xmm7                   ; XMM7.low = 1.0
    shufps xmm4, xmm4, 0
    divps xmm4, xmm3
    mulps xmm1, xmm4
    mulps xmm2, xmm4
    movups xmm4, [edi + 0x10]           ; the BVH's origin vector
    shufps xmm4, xmm4, 0xa4
    movaps xmm5, xmm4
    addps xmm4, xmm1                    ; lower corner
    addps xmm5, xmm2                    ; upper corner

    mov eax, [ebp + 0x18]               ; cast max grows the node's lower bound
    LOAD_XYZZ xmm1, eax
    subps xmm4, xmm1
    mov eax, [ebp + 0x14]               ; cast min grows the node's upper bound
    LOAD_XYZZ xmm1, eax
    subps xmm5, xmm1
    movaps [esp + 0x60], xmm4
    movaps [esp + 0x70], xmm5

    ; Live inputs of the unchanged X slab, including XMM6 = 0 for tmax > 0.
    mov ecx, [ebp + 0x0c]               ; ray origin
    movss xmm3, [esp + 0x30]            ; inverse X direction
    mov eax, [esp + 0xa0]               ; X sign as a byte offset into the bounds
    shl eax, 4
    lea edx, [esp + 0x70]
    jmp 0xc3676
