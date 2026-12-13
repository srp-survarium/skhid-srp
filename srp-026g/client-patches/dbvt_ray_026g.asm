; Patch 225: btDbvt::rayTestInternal with its stack on the stack
; (rust/patches/src/dbvt_ray.toml's `code` hook).
;
; btDbvt::rayTestInternal (0xB5CA0, stdcall, `ret 20h`: root, rayFrom,
; rayDirectionInverse, signs[3], lambda_max, aabbMin, aabbMax, the
; BroadphaseRayTester {its btBroadphaseRayCallback}; ECX unused; called by
; btDbvtBroadphase::rayTest 0xB4FE0 for each of its two trees, the walk of
; every ray test and convex sweep) walks the tree depth first: it pops a
; node, tests the ray against the node's box grown by the cast shape's box
; (btRayAabb2), pushes childs[0] then childs[1] of an internal node that
; passes, and gives a leaf that passes to the callback's process (vtable +4).
; Its stack is a btAlignedObjectArray of 128 pointers: a btAlignedAlloc, a
; loop of 128 stores and a btAlignedFree each call, and the two boxes stored
; as floats and read back as 16 bytes (a store forwarding stall each) for
; every node.
;
; The same walk here: the same nodes in the same order, each with the same
; float operations on the same operands (subps and mulps on independent
; axes, comiss as before), the same compares and jumps, so the same leaves
; reach the callback in the same order. The stack is 256 pointers of this
; frame. The masks for negative axes, the ray's origin and inverse direction
; and the two cast boxes are determined once per call (Bullet's const
; references: no callback writes them). An internal node
; whose children do not fit walks its subtree in a call of its own (the same
; arguments, the node as the root): the stack is LIFO, so its subtree's
; leaves come next in the original too, in the same order. The allocation
; counters gNumAlignedAllocs/Free (0x1F1D38C/0x1F1D390, never read) are
; not counted. check_dbvt_ray_026g.py runs both on made-up trees and rays.
bits 32
section .text

ENTRIES     equ 256                 ; the stack's pointers
; Each input is two packed pairs for X and Y, one pair for Z with
; +0 in both unused lanes. Every slot starts on a 16-byte boundary.
SUB_XY      equ 0
SUB_Z       equ 16
FROM_XY     equ 32
FROM_Z      equ 48
INV_XY      equ 64
INV_Z       equ 80
MASK_XY     equ 96
MASK_Z      equ 112
STACK       equ 128
LOCALS      equ STACK + 4 * ENTRIES

%define ROOT        dword [ebp + 8]
%define RAY_FROM    dword [ebp + 12]
%define RAY_INV     dword [ebp + 16]
%define SIGNS       dword [ebp + 20]
%define LAMBDA_MAX  dword [ebp + 24]
%define AABB_MIN    dword [ebp + 28]
%define AABB_MAX    dword [ebp + 32]
%define TESTER      dword [ebp + 36]

; Read exactly three words. The callback's signs have no fourth word.
%macro PAIRS 2
    mov eax, %1
    movq xmm0, [eax]
    movd xmm1, [eax+8]
    punpckldq xmm0, xmm0             ; x x y y
    punpckldq xmm1, xmm1             ; z z 0 0
    movaps [esp+%2], xmm0
    movaps [esp+%2+16], xmm1
%endmacro

; Given the two endpoints of each axis, exchange them exactly where
; signs[axis] is 1. No floating-point min/max on NaNs or signed zeroes.
%macro ORDER 3
    pshufd %2, %1, 0xb1              ; [1,0,3,2]
    xorps %2, %1
    andps %2, %3
    xorps %1, %2
%endmacro

global dbvt_ray_test_internal
dbvt_ray_test_internal:             ; the jump from 0xB5CA0, the original's arguments
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    and esp, -16
    sub esp, LOCALS
    mov eax, AABB_MAX
    mov edx, AABB_MIN
    movq xmm0, [eax]
    movq xmm1, [edx]
    movd xmm2, [eax+8]
    movd xmm3, [edx+8]
    unpcklps xmm0, xmm1              ; max.x min.x max.y min.y
    unpcklps xmm2, xmm3              ; max.z min.z 0 0
    movaps [esp+SUB_XY], xmm0
    movaps [esp+SUB_Z], xmm2
    PAIRS RAY_FROM, FROM_XY
    PAIRS RAY_INV, INV_XY
    mov eax, SIGNS
    movq xmm0, [eax]
    movd xmm1, [eax+8]
    xorps xmm6, xmm6
    xorps xmm7, xmm7
    psubd xmm6, xmm0                 ; each sign 0/1 becomes 0/-1
    psubd xmm7, xmm1
    punpckldq xmm6, xmm6
    punpckldq xmm7, xmm7
    movaps [esp+MASK_XY], xmm6
    movaps [esp+MASK_Z], xmm7
    lea edi, [esp + STACK]
    mov eax, ROOT
    mov [edi], eax
    mov ebx, 1                      ; the depth
.pop:
    dec ebx
    mov esi, [edi + 4*ebx]
    movups xmm0, [esi]              ; mi
    movups xmm2, [esi+16]           ; mx
    movaps xmm4, xmm0
    unpcklps xmm0, xmm2              ; mi.x mx.x mi.y mx.y
    unpckhps xmm4, xmm2              ; mi.z mx.z padding padding
    movq xmm4, xmm4                 ; discard both padding words before any arithmetic
    subps xmm0, [esp+SUB_XY]
    subps xmm4, [esp+SUB_Z]
    subps xmm0, [esp+FROM_XY]
    mulps xmm0, [esp+INV_XY]
    ORDER xmm0, xmm2, xmm6
    pshufd xmm1, xmm0, 0xff         ; tymax
    pshufd xmm3, xmm0, 0xaa         ; tymin
    pshufd xmm2, xmm0, 0x55         ; tmax (tmin stays in xmm0)
    comiss xmm0, xmm1
    ja .next                        ; tmin > tymax
    comiss xmm3, xmm2
    ja .next                        ; tymin > tmax
    comiss xmm3, xmm0
    jbe .y_min
    movaps xmm0, xmm3               ; tmin = tymin
.y_min:
    comiss xmm2, xmm1
    jbe .y_max
    movaps xmm2, xmm1               ; tmax = tymax
.y_max:
    ; Defer Z as in the original. An XY rejection must not evaluate
    ; a Z product such as 0 * infinity and raise an extra exception.
    subps xmm4, [esp+FROM_Z]
    mulps xmm4, [esp+INV_Z]
    ORDER xmm4, xmm5, xmm7
    pshufd xmm5, xmm4, 0x55
    comiss xmm0, xmm5
    ja .next                        ; tmin > tzmax
    comiss xmm4, xmm2
    ja .next                        ; tzmin > tmax
    comiss xmm4, xmm0
    jbe .z_min
    movaps xmm0, xmm4               ; tmin = tzmin
.z_min:
    comiss xmm2, xmm5
    jbe .z_max
    movaps xmm2, xmm5               ; tmax = tzmax
.z_max:
    movss xmm1, LAMBDA_MAX
    comiss xmm1, xmm0
    jbe .next                       ; not tmin < lambda_max
    xorps xmm1, xmm1
    comiss xmm2, xmm1
    jbe .next                       ; not tmax > 0
    mov eax, [esi + 28h]            ; childs[1]: 0 for a leaf
    test eax, eax
    jz .leaf
    cmp ebx, ENTRIES - 2
    ja .deep
    mov ecx, [esi + 24h]
    ; Both children will be popped. The last word of the 44-byte node
    ; can be in a second cache line even when its box starts in the first.
    prefetcht0 [eax]
    prefetcht0 [ecx]
    prefetcht0 [eax+40]
    prefetcht0 [ecx+40]
    mov [edi + 4*ebx], ecx          ; childs[0], then childs[1] (popped first)
    mov [edi + 4*ebx + 4], eax
    add ebx, 2
    jmp .pop
.leaf:
    mov ecx, TESTER
    mov ecx, [ecx]                  ; its btBroadphaseRayCallback
    mov edx, [ecx]
    push dword [esi + 24h]          ; the leaf's proxy
    call [edx + 4]                  ; process (thiscall, ret 4)
.reload:                            ; the callback and recursive walk may clobber all XMMs
    movaps xmm6, [esp+MASK_XY]
    movaps xmm7, [esp+MASK_Z]
.next:
    test ebx, ebx
    jnz .pop
    lea esp, [ebp-12]
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret 20h
.deep:                              ; no room for its children: its subtree now, in a call of its own
    push TESTER
    push AABB_MAX
    push AABB_MIN
    push LAMBDA_MAX
    push SIGNS
    push RAY_INV
    push RAY_FROM
    push esi
    call dbvt_ray_test_internal
    jmp .reload
