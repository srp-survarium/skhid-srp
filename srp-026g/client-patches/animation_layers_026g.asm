; Patch 296: a bone's layers mixed from the animations that reach it, found
; once a bone (rust/patches/src/animation_layers.toml's `code` hook).
;
; bone_matrices_computer::computed_local_bone_matrix (0x3B23A0; stdcall: the
; computer, the out matrix, the bone, its mask, the flag; `ret 14h`; called
; by compute_skeleton_branch 0x3B27B7, the one-bone chain 0x3B2906 and
; compute_skeleton_branch_local 0x3B29BB for every bone of every pose: the
; drawn bodies, the hit models, the head after each restore) mixes the bone's
; transform of each layer (the computer's +10h, one more than the highest
; layer of its animations) with computed_local_bone_transform (0x3B2050),
; then joins the layers and makes the matrix. Each of those calls walks all
; the computer's animations (+8 begin, +0Ch count, entries of 0B0h) for the
; few that count: of the computer's object (the parameters' +30h, the
; parameters at +0A8h), weighted (+68h not 0, an unordered NaN counts), of
; the layer (+54h) and of the bone's mask (+58h & mask not 0). It allocates
; three lists of them on the stack (_alloca_probe_16), and an empty layer
; still runs the three mixes. With L layers and N animations a bone takes L
; walks of N.
;
; Here the walk is made once a bone, keeping the animations of the object,
; weighted and of the mask in their order; each layer then takes its own
; from them, in that order, and is made as computed_local_bone_transform
; makes it: evaluate_frame (0x3B3180) at the animation's time x 30 (the
; factor at 0x91A7EC) with the current domains 0, its translation, rotation
; and scale each with the weight (the weight copied through the x87 as the
; game's push_back copies it), layer 0's weights of the translations
; normalized as the game's (the sums, the 1.0 for an empty or non-positive
; sum, the epsilon at 0x9CBA48, the overweight flag at the computer's +14h
; set where the game sets it), mix_scales (0x3B1FB0) with the flag or
; (1, 1, 1) without, mix_rotations (0x3B1C10, normalized for layer 0) and
; mix_translations (0x3B1B60). A layer none of them reaches is what those
; mixes give an empty list: translation (0, 0, 0), rotation (0, 0, 0, 1),
; scale (1, 1, 1), visible. The layers' records are where the game keeps
; them ([ebp-10h] .. [ebp-0Ch]) and the game's own code joins them from
; 0x3B2400 on, in the game's frame. The same operations on the same values in
; the same order: the same floats, the same flag.
; check_animation_layers_026g.py runs both on the same poses.
bits 32
section .text

extern engine_evaluate_frame        ; (values, channels, time, current domains, count)
extern engine_mix_rotations         ; (list, out, normalized)
extern engine_mix_translations      ; (list, out)
extern engine_mix_scales            ; (list, out)

%define JOIN        0x3B2400        ; computed_local_bone_matrix after its loop of layers
%define FPS         0x91A7EC        ; the time's factor, 30.0
%define ONE         0xA70884        ; 1.0
%define EPSILON     0x9CBA48        ; is_similar's, 1e-5
%define HALF        0x927A44        ; 0.5

; the arguments, the game's frame (EBP)
%define COMPUTER    dword [ebp + 8]
%define BONE        dword [ebp + 10h]
%define MASK        dword [ebp + 14h]
%define FLAG        byte [ebp + 18h]
; the game's records of the layers (its JOIN reads them)
%define RECORDS     dword [ebp - 10h]
%define RECORDS_END dword [ebp - 0Ch]
%define RECORDS_CAP dword [ebp - 8]
; this code's own, in the game's frame below them (its join writes over them)
%define LIST        dword [ebp - 14h]   ; the animations that reach the bone
%define LIST_END    dword [ebp - 18h]
%define LAYER       dword [ebp - 1Ch]
%define ARRAYS      dword [ebp - 20h]   ; translations, rotations, scales: SPAN each
%define SPAN        dword [ebp - 24h]
%define STATE       dword [ebp - 28h]
%define TEMP        dword [ebp - 2Ch]
%define TRANSLATIONS (ebp - 38h)        ; {begin, end, capacity end}
%define ROTATIONS   (ebp - 44h)
%define SCALES      (ebp - 50h)
%define CURRENT     (ebp - 78h)         ; 9 current domains
%define VALUES      (ebp - 0A0h)        ; 9 floats
%define MIXED_T     (ebp - 0B0h)
%define MIXED_R     (ebp - 0C0h)
%define MIXED_S     (ebp - 0D0h)

; ESP lowered by %1 bytes (a register, destroyed), every page touched on the way
%macro allocate 1
%%page:
    cmp %1, 1000h
    jb %%last
    sub esp, 1000h
    test [esp], esp
    sub %1, 1000h
    jmp %%page
%%last:
    sub esp, %1
    test [esp], esp
%endmacro

; the next entry of a list (%1 its {begin, end, cap}): the values at %2, the state's weight
%macro append 2
    mov edx, [%1 + 4]
    movq xmm0, [%2]
    movq [edx], xmm0
    mov ecx, [%2 + 8]
    mov [edx + 8], ecx
    fld dword [eax + 68h]
    fstp dword [edx + 0Ch]
    add dword [%1 + 4], 10h
%endmacro

global animation_layers_local_bone_matrix
animation_layers_local_bone_matrix:     ; the jump from 0x3B23A0, the stack as at its entry
    push ebp
    mov ebp, esp
    sub esp, 108h
    push ebx
    push esi
    push edi                    ; ESP = EBP - 114h, as the game's
    mov ebx, COMPUTER
    mov eax, [ebx + 10h]        ; the layers' records, 2Ch each
    imul eax, eax, 2Ch
    mov esi, eax
    allocate eax
    mov RECORDS, esp
    add esi, esp
    mov RECORDS_END, esi
    mov RECORDS_CAP, esi
    mov eax, [ebx + 0Ch]        ; a place for each animation
    shl eax, 2
    allocate eax
    mov LIST, esp

    mov esi, [ebx + 8]          ; the animations
    mov eax, [ebx + 0Ch]
    imul eax, eax, 0B0h
    add eax, esi
    mov TEMP, eax
    mov edi, esp                ; the list's end
    mov ecx, [ebx]              ; the computer's object
    mov edx, MASK
    xorps xmm3, xmm3
.walk:
    cmp esi, TEMP
    je .walked
    mov eax, [esi + 0A8h]       ; its parameters
    cmp [eax + 30h], ecx
    jne .next
    movss xmm0, [esi + 68h]
    ucomiss xmm0, xmm3
    jne .weighted
    jnp .next                   ; weight 0: equal and ordered
.weighted:
    test [eax + 58h], edx
    jz .next
    mov [edi], esi
    add edi, 4
.next:
    add esi, 0B0h
    jmp .walk
.walked:
    mov LIST_END, edi
    mov eax, edi
    sub eax, LIST
    shl eax, 2                  ; 16 bytes an entry
    mov SPAN, eax
    lea eax, [eax + eax*2]
    allocate eax
    mov ARRAYS, esp
    and esp, -16

    mov LAYER, 0
.layer:
    mov eax, LAYER
    cmp eax, [ebx + 10h]
    jae .joined
    mov eax, ARRAYS             ; the three lists, empty
    mov ecx, SPAN
    mov [TRANSLATIONS], eax
    mov [TRANSLATIONS + 4], eax
    add eax, ecx
    mov [TRANSLATIONS + 8], eax
    mov [ROTATIONS], eax
    mov [ROTATIONS + 4], eax
    add eax, ecx
    mov [ROTATIONS + 8], eax
    mov [SCALES], eax
    mov [SCALES + 4], eax
    add eax, ecx
    mov [SCALES + 8], eax
    mov esi, LIST
.animation:
    cmp esi, LIST_END
    je .mix
    mov eax, [esi]
    add esi, 4
    mov ecx, [eax + 0A8h]
    mov edx, LAYER
    cmp [ecx + 54h], edx
    jne .animation
    mov STATE, eax
    xor ecx, ecx                ; the current domains, 0
    mov [CURRENT], ecx
    mov [CURRENT + 4], ecx
    mov [CURRENT + 8], ecx
    mov [CURRENT + 0Ch], ecx
    mov [CURRENT + 10h], ecx
    mov [CURRENT + 14h], ecx
    mov [CURRENT + 18h], ecx
    mov [CURRENT + 1Ch], ecx
    mov [CURRENT + 20h], ecx
    movzx ecx, FLAG             ; 9 channels with the scales, else 6
    neg ecx
    sbb ecx, ecx
    and ecx, 3
    add ecx, 6
    push ecx
    lea ecx, [CURRENT]
    push ecx
    movss xmm0, [eax + 6Ch]     ; the time x 30
    mulss xmm0, [FPS]
    sub esp, 4
    movss [esp], xmm0
    mov edx, [eax + 54h]        ; the animation: its bone's channels
    mov ecx, BONE
    mov ecx, [ecx + 14h]
    lea ecx, [ecx + ecx*8]
    mov eax, [edx]
    lea ecx, [eax + ecx*8]
    mov ecx, [ecx + edx + 44h]
    lea ecx, [ecx + ecx*8]
    mov eax, [edx + 14h]
    lea ecx, [eax + ecx*8]
    add ecx, edx
    push ecx
    lea ecx, [VALUES]
    push ecx
    call engine_evaluate_frame
%ifdef SRP_LAB_MOTION
    ; Only V2 needs joints beyond Item and offset. The handler checks
    ; the full names and the held gun's fire clips before changing a sample.
    extern weapon_lab_on_sample
    extern SRP_LAB_HAS_MOTION
    cmp dword [SRP_LAB_HAS_MOTION], 0
    je .unchanged
    mov ecx, BONE
    mov edx, [ecx]
    test edx, edx
    jz .unchanged
    cmp dword [SRP_LAB_HAS_MOTION], 2
    je .sample
    mov al, [edx]
    or al, 20h
    cmp al, 'i'
    je .sample
    cmp al, 'o'
    jne .unchanged
.sample:
    mov eax, STATE
    call weapon_lab_on_sample
.unchanged:
%endif
    add esp, 14h
    mov eax, STATE
    append TRANSLATIONS, VALUES
    append ROTATIONS, VALUES + 0Ch
    append SCALES, VALUES + 18h
    jmp .animation

.mix:
    mov edx, LAYER
    imul edx, edx, 2Ch
    add edx, RECORDS
    mov eax, [TRANSLATIONS]
    cmp eax, [TRANSLATIONS + 4]
    jne .reached
    xor eax, eax                ; none reaches it: what the mixes give an empty list
    mov [edx], eax
    mov [edx + 4], eax
    mov [edx + 8], eax
    mov [edx + 0Ch], eax
    mov [edx + 10h], eax
    mov [edx + 14h], eax
    mov eax, [ONE]
    mov [edx + 18h], eax
    mov [edx + 1Ch], eax
    mov [edx + 20h], eax
    mov [edx + 24h], eax
    mov byte [edx + 28h], 1
    jmp .next_layer

.reached:
    cmp LAYER, 0
    jne .scales
    movss xmm2, [ONE]           ; layer 0: the translations' weights to a sum of 1
    xorps xmm3, xmm3
    mov edx, [TRANSLATIONS]
    mov ecx, [TRANSLATIONS + 4]
    movaps xmm0, xmm3
    mov eax, edx
.sum:
    movss xmm1, [eax + 0Ch]
    add eax, 10h
    addss xmm1, xmm0
    movaps xmm0, xmm1
    cmp eax, ecx
    jne .sum
    comiss xmm3, xmm0
    jb .total
    movaps xmm0, xmm2           ; a sum not above 0: 1
.total:
    movaps xmm1, xmm0
    subss xmm1, xmm2
    movss TEMP, xmm1
    and TEMP, 7FFFFFFFh
    movss xmm1, [EPSILON]
    comiss xmm1, TEMP
    ja .scales                  ; within the epsilon of 1
    movaps xmm1, xmm2
    divss xmm1, xmm0
    lea eax, [edx + 0Ch]
.normalize:
    movss xmm0, [eax]
    mulss xmm0, xmm1
    movss [eax], xmm0
    add eax, 10h
    lea esi, [eax - 0Ch]
    cmp esi, ecx
    jne .normalize
    movaps xmm0, xmm3
    mov eax, edx
.resum:
    movss xmm1, [eax + 0Ch]
    add eax, 10h
    addss xmm1, xmm0
    movaps xmm0, xmm1
    cmp eax, ecx
    jne .resum
    cmp byte [ebx + 14h], 0
    jne .scales
    movaps xmm1, xmm2
    subss xmm1, xmm0
    movss TEMP, xmm1
    and TEMP, 7FFFFFFFh
    movss xmm0, TEMP
    comiss xmm0, [HALF]
    jb .scales
    mov byte [ebx + 14h], 1     ; overweighted

.scales:
    cmp FLAG, 0
    je .unit
    lea eax, [MIXED_S]
    push eax
    lea eax, [SCALES]
    push eax
    call engine_mix_scales
    add esp, 8
    jmp .rotations
.unit:
    mov eax, [ONE]
    mov [MIXED_S], eax
    mov [MIXED_S + 4], eax
    mov [MIXED_S + 8], eax
.rotations:
    xor eax, eax
    cmp LAYER, 1
    setb al                     ; layer 0: normalized
    push eax
    lea eax, [MIXED_R]
    push eax
    lea eax, [ROTATIONS]
    push eax
    call engine_mix_rotations
    add esp, 0Ch
    lea eax, [MIXED_T]
    push eax
    lea eax, [TRANSLATIONS]
    push eax
    call engine_mix_translations
    add esp, 8
    mov edx, LAYER              ; the record, as computed_local_bone_transform writes it
    imul edx, edx, 2Ch
    add edx, RECORDS
    movq xmm0, [MIXED_T]
    movq [edx], xmm0
    mov eax, [MIXED_T + 8]
    mov [edx + 8], eax
    movq xmm0, [MIXED_R]
    movq [edx + 0Ch], xmm0
    movq xmm0, [MIXED_R + 8]
    movq [edx + 14h], xmm0
    movq xmm0, [MIXED_S]
    movq [edx + 1Ch], xmm0
    mov eax, [MIXED_S + 8]
    mov [edx + 24h], eax
    mov byte [edx + 28h], 1
.next_layer:
    inc LAYER
    jmp .layer

.joined:
    jmp JOIN                    ; the game's join of the layers, from [ebp-10h] .. [ebp-0Ch]
