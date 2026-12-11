; Patch 136 (build 2777): time_channel::domain without a division per step
; and four knots a try (rust/patches/src/animation_math.toml's `code` hook;
; the sines, cosines and atan2 of the same patch are its Rust `call` hooks,
; animation_math.rs).
;
; time_channel<float4>::domain (0x3B3340; EAX the channel {+0 the knot count
; n, +4 the offset of its memory from the channel: n float4 domains, then n
; float knots}, XMM2 the time, [esp+4] the current domain, `ret 4`; called
; only by evaluate_frame 0x3B31A6, for each channel of each bone of each
; animation every frame) clamps the time to the first and last knots and
; looks for the domain j with knots[j] <= t <= knots[j+1], trying
; j = (current + i) mod n for i = 0, 1, ... (the source's
; `( i + current_domain ) % m_knots_count`, its bound dropped by the
; compiler: it never stops before it finds one), a `div` each try. It stores
; j at the current and returns it. computed_local_bone_transform 0x3B2050
; passes a current of 0 for every channel, so the tries walk the knots from
; the first: on long animations most of the search.
;
; The same search here, try for try: the first j is current mod n (no
; division when current < n), and each next j is the previous + 1, 0 at n --
; the same (current + i) mod n, also where current + i wraps past 2^32 (then
; 0 mod n = 0). From a current under n, the tries up to j = n - 2 are made
; four at a time (the same ordered compares, knots[j] <= t and
; t <= knots[j+1], in SSE lanes; the first lane that holds is the first try
; that does), reading only knots[0 .. n-1]; the rest one at a time as before.
; The clamp, the compares and the result are the original's; what the caller
; can see after the return is too: EAX = EDX = j, ECX = n, XMM0 the clamped
; time, XMM1 knots[j+1], XMM2..7 EBX ESI EDI EBP kept, the argument popped. A
; count of 0 divides by 0 as the original's first try does.
; check_animation_math_026g.py runs both on the same channels.
bits 32
section .text

global animation_math_domain
animation_math_domain:          ; the jump from 0x3B3340: eax the channel, xmm2 t, [esp+4] the current
    push ebx
    push esi
    push edi
    push ebp
    mov ecx, [eax]              ; n
    mov esi, ecx
    shl esi, 4
    add esi, [eax + 4]
    add esi, eax                ; the knots: channel + offset + 16 n
    movss xmm1, [esi]           ; knots[0]
    movss xmm0, [esi + ecx*4 - 4]   ; knots[n - 1]
    comiss xmm1, xmm2
    jb .above_first
    movaps xmm0, xmm1           ; t <= knots[0]: knots[0]
    jmp .clamped
.above_first:
    comiss xmm0, xmm2
    jb .clamped                 ; t > knots[n - 1] (or unordered): knots[n - 1]
    movaps xmm0, xmm2           ; t
.clamped:
    mov ebx, [esp + 20]         ; the current domain's place
    mov edi, [ebx]              ; current + i, i = 0
    mov eax, edi
    cmp edi, ecx
    jb .from_current            ; current < n: j = current
    xor edx, edx
    div ecx                     ; j = current mod n
    mov eax, edx
    jmp .try
.from_current:                  ; j = current + i = edi, no wrap before j = n
    lea ebp, [ecx - 5]          ; the last j whose four tries read knots[j .. j+4] within n
    cmp eax, ebp
    jg .try                     ; (signed: n < 5 too)
    sub esp, 48
    movups [esp], xmm3
    movups [esp + 16], xmm4
    movups [esp + 32], xmm5
    movaps xmm3, xmm0
    shufps xmm3, xmm3, 0        ; the clamped time in every lane
.four:
    movups xmm1, [esi + eax*4]  ; knots[j .. j+3]
    movups xmm4, [esi + eax*4 + 4]  ; knots[j+1 .. j+4]
    movaps xmm5, xmm3
    cmpleps xmm1, xmm3          ; knots[j] <= t (ordered)
    cmpleps xmm5, xmm4          ; t <= knots[j+1] (ordered)
    andps xmm1, xmm5
    movmskps edx, xmm1
    test edx, edx
    jnz .four_found
    add eax, 4
    cmp eax, ebp
    jle .four
    movups xmm3, [esp]
    movups xmm4, [esp + 16]
    movups xmm5, [esp + 32]
    add esp, 48
    mov edi, eax                ; current + i = j
    jmp .try
.four_found:
    bsf edx, edx
    add eax, edx                ; the first lane that holds
    movups xmm3, [esp]
    movups xmm4, [esp + 16]
    movups xmm5, [esp + 32]
    add esp, 48
    movss xmm1, [esi + eax*4 + 4]   ; knots[j + 1], as the found try loads it
    jmp .found
.try:
    comiss xmm0, [esi + eax*4]
    jb .next                    ; t < knots[j] (or unordered)
    movss xmm1, [esi + eax*4 + 4]
    comiss xmm1, xmm0
    jae .found                  ; knots[j + 1] >= t
.next:
    inc eax
    cmp eax, ecx
    jb .wrapped
    xor eax, eax                ; j + 1 = n: 0
.wrapped:
    add edi, 1
    jnz .try
    xor eax, eax                ; current + i wrapped to 0: 0 mod n
    jmp .try
.found:
    mov [ebx], eax
    mov edx, eax
    pop ebp
    pop edi
    pop esi
    pop ebx
    ret 4

; evaluate_frame's channel loop. A two-knot channel has one interval when
; its knots are ordered. From a current of zero the first try succeeds for
; every clamped time, including either endpoint and equal knots. The cubic
; below the hook still uses the original, unclamped time.
global animation_math_evaluate_channel
animation_math_evaluate_channel:
    cmp dword [esi], 2
    jne .search
    cmp dword [ebx + edi], 0    ; evaluate_frame's current for this channel
    jne .search
    mov ecx, [esi + 4]          ; channel-relative offset to the coefficients
    lea eax, [esi + ecx]
    movss xmm0, [eax + 36]      ; two 16-byte coefficient sets, then the knots
    comiss xmm0, [eax + 32]
    jb .search                  ; reversed or unordered
    comiss xmm2, xmm2           ; preserve COMISS's invalid exception for a NaN time
    mov dword [ebx + edi], 0    ; domain's write
    mov eax, ecx                ; j * 16 + offset
    mov edx, 8                  ; j + n * 4
    jmp 0x3B31BE                ; original cubic with its own register inputs
.search:
    lea eax, [ebx + edi]        ; replay the three displaced instructions
    push eax
    mov eax, esi
    jmp 0x3B31A6                ; original call to time_channel::domain
