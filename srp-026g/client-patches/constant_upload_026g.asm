; Patch 134 (build 2777): shader constants cost the render thread less, with
; the same bytes on the GPU (rust/patches/src/constant_upload.toml's four
; `code` hooks; README "Shader constants: a faster copy, no upload of
; unchanged bytes").
;
; A shader_constant_buffer (0x68 bytes) keeps its constants in a block of
; its own (+58h, the shadow, +5Ch bytes), a dynamic ID3D11Buffer (+60h) and
; m_changed (+64h). Before each draw the backend copies every bound
; constant of the shader's tables into the shadows (set_memory 0x11B5A0, from
; the tables' assign loops 0x3D63D4/0x3D6714/0x3D6904 and 67 other places),
; then update (0x3DDFD0) maps each buffer with m_changed set
; (Map WRITE_DISCARD), copies the whole shadow and unmaps it. In 0.26g
; set_memory sets m_changed always (the 0.10b source set it only when a byte
; differed), so every bound buffer is uploaded before every draw.
;
; - constant_upload_set_memory (0x11B5A0, the whole function): the same copy
;   16 bytes at a time, not one; the registers left as the original leaves
;   them (EAX = ECX = the end written, DL the first differing byte pair's
;   XOR or 0, EDX's upper bytes, EBX, ESI, EDI, EBP and XMM0/XMM1 kept),
;   m_changed set.
; - constant_upload_alloc, constant_upload_zero (0x3DDFA1, 0x3DDFAC, the
;   constructor): the shadow's block is 2 x size + 16 bytes, all zeros: the
;   shadow, then the upload's state (a dword: 0 never uploaded, 1 uploaded)
;   and 12 bytes, then a copy of the shadow as last uploaded.
; - constant_upload_update (0x3DDFD0, update's start): with m_changed set it
;   compares the shadow with that copy, updating it from the first differing
;   chunk (or byte in the tail) onwards. When the buffer was
;   uploaded before and no byte differs, the GPU's buffer already holds these
;   bytes, so it only clears m_changed, as the upload does; else the
;   original's Map, copy and Unmap. Nothing else writes these GPU buffers
;   (every Map of the exe checked: update's at 0x3DDFFA is the only one of a
;   constant buffer; a dynamic buffer takes no UpdateSubresource).
bits 32
section .text

%define CB_DATA 58h             ; the shadow
%define CB_SIZE 5Ch             ; its bytes (a constant buffer's, a multiple of 16)
%define CB_CHANGED 64h          ; m_changed
%define TRAILER 16              ; past the shadow: the upload's state, then 12 bytes, then the copy
%define UPLOADED 1              ; the state once update has uploaded the buffer (0 before)
%define CTOR_ALLOC_BACK 0x3DDFA7    ; the constructor's call of malloc_impl (0xE4F90, EAX the bytes)
%define CTOR_ZERO_BACK 0x3DDFB2     ; its push of the block, then memset (0x424500)
%define UPDATE_UPLOAD 0x3DDFDD      ; update after its je: Map, memcpy, Unmap, m_changed = 0

; set_memory(EAX source, ECX bytes, ESI offset, [esp+4] the buffer), ret 4:
; copies min(ECX, size - offset) bytes (unsigned, as the original) from the
; source to shadow + offset.
global constant_upload_set_memory
constant_upload_set_memory:
    push ebp
    mov ebp, [esp + 8]
    push edi
    push ebx
    mov edi, eax                ; the source
    mov eax, [ebp + CB_SIZE]
    sub eax, esi
    cmp ecx, eax
    jbe .counted
    mov ecx, eax
.counted:
    mov eax, [ebp + CB_DATA]
    add eax, esi                ; the first byte written
    lea ebx, [eax + ecx]        ; the end
    xor dl, dl                  ; no byte has differed
.check_scalar:                  ; (the AVX2 variant comes here under 16 bytes)
    cmp ecx, 4
    jne .check_size
    mov dl, [edi]               ; a differing first byte starts the native forward copy
    xor dl, [eax]
    jnz .store
    mov ecx, [edi]              ; an equal scalar needs no copy or XMM saves
    cmp ecx, [eax]
    je .finished_scalar
    jmp .scalar
.check_size:
    cmp ecx, 16
    jb .scalar
    sub esp, 32
    movdqu [esp], xmm0
    movdqu [esp + 16], xmm1
    sub ebx, 16                 ; last full chunk's starting address
.compare:
    movdqu xmm0, [edi]
    movdqu xmm1, [eax]
    pcmpeqb xmm1, xmm0
    pmovmskb ecx, xmm1
    xor ecx, 0FFFFh
    jnz .differs
    add eax, 16
    add edi, 16
    cmp eax, ebx
    jbe .compare
    jmp .end_chunks
.differs:                       ; the first that differs, as the original's DL
    bsf ecx, ecx
    mov dl, [eax + ecx]
    xor dl, [edi + ecx]
    jmp .store_chunk            ; XMM0 still holds the differing chunk
.copy:
    movdqu xmm0, [edi]
.store_chunk:
    movdqu [eax], xmm0
    add eax, 16
    add edi, 16
    cmp eax, ebx
    jbe .copy
.end_chunks:
    add ebx, 16
    movdqu xmm0, [esp]
    movdqu xmm1, [esp + 16]
    add esp, 32
.scalar:                        ; finish in byte order (under 16 left)
    cmp eax, ebx
    je .finished_scalar
.byte:
    test dl, dl
    jnz .store
    mov dl, [edi]
    xor dl, [eax]
    jz .next_byte
.store:
    mov cl, [edi]
    mov [eax], cl
.next_byte:
    inc eax
    inc edi
    cmp eax, ebx
    jne .byte
.finished_scalar:
    mov eax, ebx
    mov ecx, eax
    pop ebx
    pop edi
    mov byte [ebp + CB_CHANGED], 1
    pop ebp
    ret 4

; the constructor, `mov ecx,[edi+5Ch] / push eax / mov eax,ecx` before
; malloc_impl (EDI the buffer, EAX the description): room for the copy
global constant_upload_alloc
constant_upload_alloc:
    mov ecx, [edi + CB_SIZE]
    push eax
    lea eax, [ecx*2 + TRAILER]
    jmp CTOR_ALLOC_BACK

; the constructor, `mov edx,[edi+5Ch] / push edx / push 0` before memset
; (EAX the block): all of it zeros, the state "never uploaded"
global constant_upload_zero
constant_upload_zero:
    mov edx, [edi + CB_SIZE]
    lea edx, [edx*2 + TRAILER]
    push edx
    push 0
    jmp CTOR_ZERO_BACK

; update(ESI the buffer), its `sub esp,14h / cmp byte [esi+64h],0`; the
; caller (0x3D6415) keeps EBX, EDI and EBP
global constant_upload_update
constant_upload_update:
    cmp byte [esi + CB_CHANGED], 0
    je .clean
    push edi
    push ebx
    mov eax, [esi + CB_DATA]
    mov ecx, [esi + CB_SIZE]
    lea edi, [eax + ecx]        ; state and last-uploaded copy follow the shadow
    cmp dword [edi], UPLOADED
    jne .first
    add edi, TRAILER
    mov ebx, ecx
    shr ebx, 4
    jz .tail
.scan:
    movdqu xmm0, [eax]
    movdqu xmm1, [edi]
    pcmpeqb xmm1, xmm0
    pmovmskb edx, xmm1
    cmp edx, 0FFFFh
    jne .different
    add eax, 16
    add edi, 16
    dec ebx
    jnz .scan
.tail:
    and ecx, 15
    jz .same
.check_byte:
    mov dl, [eax]
    cmp dl, [edi]
    jne .copy
    inc eax
    inc edi
    dec ecx
    jnz .check_byte
.same:
    pop ebx
    pop edi
    mov byte [esi + CB_CHANGED], 0
    ret
.first:
    mov dword [edi], UPLOADED
    add edi, TRAILER
    jmp .copy
.different:
    and ecx, 15
    shl ebx, 4
    add ecx, ebx                ; includes the chunk that differed
.copy:
    push esi
    mov esi, eax
    rep movsb
    pop esi
    pop ebx
    pop edi
    jmp .upload
.clean:
    ret
.upload:
    sub esp, 14h
    jmp UPDATE_UPLOAD

; ---- AVX2 variants (vostok::cpu, patch 293: the sites jump here when the
; processor has AVX2 and the OS saves the YMM registers) ----
; The same compares and copies 32 bytes a step, then one 16-byte step, then
; the baselines' own byte tails: the same bytes written, the same registers
; left (DL, EDX's upper bytes, EAX, ECX), VZEROUPPER before the game's code.

global constant_upload_set_memory_avx2
constant_upload_set_memory_avx2:
    push ebp
    mov ebp, [esp + 8]
    push edi
    push ebx
    mov edi, eax                ; the source
    mov eax, [ebp + CB_SIZE]
    sub eax, esi
    cmp ecx, eax
    jbe .counted
    mov ecx, eax
.counted:
    mov eax, [ebp + CB_DATA]
    add eax, esi                ; the first byte written
    lea ebx, [eax + ecx]        ; the end
    xor dl, dl
    cmp ecx, 16                 ; a scalar of 4 and anything under 16: the baseline's way
    jb constant_upload_set_memory.check_scalar
    sub esp, 32
    movdqu [esp], xmm0
    movdqu [esp + 16], xmm1
.compare32:
    lea ecx, [eax + 32]
    cmp ecx, ebx
    ja .compare16
    vmovdqu ymm0, [edi]
    vpcmpeqb ymm1, ymm0, [eax]
    vpmovmskb ecx, ymm1
    not ecx
    test ecx, ecx
    jnz .differs
    add eax, 32
    add edi, 32
    jmp .compare32
.compare16:
    lea ecx, [eax + 16]
    cmp ecx, ebx
    ja .end_chunks
    vmovdqu xmm0, [edi]
    vpcmpeqb xmm1, xmm0, [eax]
    vpmovmskb ecx, xmm1
    xor ecx, 0FFFFh
    jnz .differs
    add eax, 16
    add edi, 16
    jmp .end_chunks
.differs:                       ; the first that differs, as the original's DL
    bsf ecx, ecx
    mov dl, [eax + ecx]
    xor dl, [edi + ecx]
.copy32:
    lea ecx, [eax + 32]
    cmp ecx, ebx
    ja .copy16
    vmovdqu ymm0, [edi]
    vmovdqu [eax], ymm0
    add eax, 32
    add edi, 32
    jmp .copy32
.copy16:
    lea ecx, [eax + 16]
    cmp ecx, ebx
    ja .end_chunks
    vmovdqu xmm0, [edi]
    vmovdqu [eax], xmm0
    add eax, 16
    add edi, 16
.end_chunks:
    vzeroupper
    movdqu xmm0, [esp]
    movdqu xmm1, [esp + 16]
    add esp, 32
    jmp constant_upload_set_memory.scalar

global constant_upload_update_avx2
constant_upload_update_avx2:
    cmp byte [esi + CB_CHANGED], 0
    je constant_upload_update.clean
    push edi
    push ebx
    mov eax, [esi + CB_DATA]
    mov ecx, [esi + CB_SIZE]
    lea edi, [eax + ecx]
    cmp dword [edi], UPLOADED
    jne constant_upload_update.first
    add edi, TRAILER
    mov ebx, ecx
    shr ebx, 4                  ; the chunks left
    cmp ebx, 2
    jb .scan16
.scan32:
    vmovdqu ymm0, [eax]
    vpcmpeqb ymm0, ymm0, [edi]
    vpmovmskb edx, ymm0
    cmp edx, -1
    jne .different32
    add eax, 32
    add edi, 32
    sub ebx, 2
    cmp ebx, 2
    jae .scan32
    vzeroupper
    movzx edx, dx               ; as the baseline's last equal chunk left it
.scan16:
    test ebx, ebx
    jz constant_upload_update.tail
    vmovdqu xmm0, [eax]         ; the one chunk left (VEX.128: the upper halves zeroed)
    vpcmpeqb xmm0, xmm0, [edi]
    vpmovmskb edx, xmm0
    cmp edx, 0FFFFh
    jne constant_upload_update.different
    add eax, 16
    add edi, 16
    dec ebx
    jmp constant_upload_update.tail
.different32:
    vzeroupper
    cmp dx, -1
    jne .first_differs
    shr edx, 16                 ; the second chunk differs: the baseline's mask of it
    add eax, 16
    add edi, 16
    dec ebx
    jmp constant_upload_update.different
.first_differs:
    movzx edx, dx
    jmp constant_upload_update.different
