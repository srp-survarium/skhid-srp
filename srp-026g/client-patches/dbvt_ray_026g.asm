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
; float operations on the same operands (subss, mulss, comiss: SSE floats, as
; the original's), the same compares and jumps, so the same leaves reach the
; callback in the same order. What differs: the stack is 256 pointers of
; this frame; the per-axis choice of bounds[signs[a]] and bounds[1 -
; signs[a]] (which node coordinate and which of aabbMin/aabbMax) is made once
; a call; the ray's from, inverse direction and the two boxes are read once a
; call (Bullet's const references: no callback writes them). An internal node
; whose children do not fit walks its subtree in a call of its own (the same
; arguments, the node as the root): the stack is LIFO, so its subtree's
; leaves come next in the original too, in the same order. The allocation
; counters gNumAlignedAllocs/Free (0x1F1D38C/0x1F1D390, never read) are
; not counted. check_dbvt_ray_026g.py runs both on made-up trees and rays.
bits 32
section .text

ENTRIES     equ 256                 ; the stack's pointers
LO          equ 0                   ; [3] the node's offset of bounds[s].a: mi (s 0) or mx (s 1)
HI          equ 12                  ; [3] of bounds[1 - s].a
LOSUB       equ 24                  ; [3] what bounds[s].a subtracts: aabbMax (s 0) or aabbMin (s 1)
HISUB       equ 36                  ; [3] of bounds[1 - s].a
FROM        equ 48                  ; [3] rayFrom
INV         equ 60                  ; [3] rayDirectionInverse
STACK       equ 72
LOCALS      equ STACK + 4 * ENTRIES

%define ROOT        dword [ebp + 8]
%define RAY_FROM    dword [ebp + 12]
%define RAY_INV     dword [ebp + 16]
%define SIGNS       dword [ebp + 20]
%define LAMBDA_MAX  dword [ebp + 24]
%define AABB_MIN    dword [ebp + 28]
%define AABB_MAX    dword [ebp + 32]
%define TESTER      dword [ebp + 36]

; axis %1: its offsets and subtrahends (ECX signs, EAX aabbMin, EDX aabbMax,
; ESI the ray's from, EDI its inverse direction)
%macro AXIS 1
    mov ebx, [ecx + 4*%1]
    shl ebx, 4                      ; bounds[s] is mi + 16 s (s 0 or 1)
    lea ebx, [ebx + 4*%1]
    mov [esp + LO + 4*%1], ebx
    xor ebx, 16
    mov [esp + HI + 4*%1], ebx
    movss xmm0, [edx + 4*%1]        ; bounds[0] = mi - aabbMax, bounds[1] = mx - aabbMin
    movss xmm1, [eax + 4*%1]
    test ebx, 16                    ; hi is mx: s 0
    jnz %%s0
    movaps xmm2, xmm0
    movaps xmm0, xmm1
    movaps xmm1, xmm2
%%s0:
    movss [esp + LOSUB + 4*%1], xmm0
    movss [esp + HISUB + 4*%1], xmm1
    movss xmm0, [esi + 4*%1]
    movss [esp + FROM + 4*%1], xmm0
    movss xmm0, [edi + 4*%1]
    movss [esp + INV + 4*%1], xmm0
%endmacro

; %1 = node[offset in slot %2] - the float in slot %3 (EAX scratch): a bound
%macro BOUND 3
    mov eax, [esp + %2]
    movss %1, [esi + eax]
    subss %1, [esp + %3]
%endmacro
; %1 = (%1 - from) * inverse direction of axis %2: tmin or tmax of the slab
%macro SLAB 2
    subss %1, [esp + FROM + 4*%2]
    mulss %1, [esp + INV + 4*%2]
%endmacro

global dbvt_ray_test_internal
dbvt_ray_test_internal:             ; the jump from 0xB5CA0, the original's arguments
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    sub esp, LOCALS
    mov ecx, SIGNS
    mov eax, AABB_MIN
    mov edx, AABB_MAX
    mov esi, RAY_FROM
    mov edi, RAY_INV
    AXIS 0
    AXIS 1
    AXIS 2
    lea edi, [esp + STACK]
    mov eax, ROOT
    mov [edi], eax
    mov ebx, 1                      ; the depth
.pop:
    dec ebx
    mov esi, [edi + 4*ebx]
    BOUND xmm0, LO + 0, LOSUB + 0   ; the six bounds first, as the original
    BOUND xmm2, HI + 0, HISUB + 0
    BOUND xmm3, LO + 4, LOSUB + 4
    BOUND xmm1, HI + 4, HISUB + 4
    BOUND xmm4, LO + 8, LOSUB + 8
    BOUND xmm5, HI + 8, HISUB + 8
    SLAB xmm0, 0                    ; tmin
    SLAB xmm2, 0                    ; tmax
    SLAB xmm3, 1                    ; tymin
    SLAB xmm1, 1                    ; tymax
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
    SLAB xmm4, 2                    ; tzmin
    SLAB xmm5, 2                    ; tzmax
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
    xorps xmm6, xmm6
    comiss xmm2, xmm6
    jbe .next                       ; not tmax > 0
    mov eax, [esi + 28h]            ; childs[1]: 0 for a leaf
    test eax, eax
    jz .leaf
    cmp ebx, ENTRIES - 2
    ja .deep
    mov ecx, [esi + 24h]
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
.next:
    test ebx, ebx
    jnz .pop
    add esp, LOCALS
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
    jmp .next
