; Patch 387. ov_read_filter has capped the frame count to fit the user's
; buffer. This is its signed native-endian branch, after the optional filter.
; Keep the original format selection, stream accounting and synthesis calls.
bits 32
section .text

global vorbis_signed_pcm
vorbis_signed_pcm:
    cmp dword [ebp+0x18], 2
    jne .stock
    mov eax, [ebp-0x28]             ; channels
    dec eax
    cmp eax, 1
    ja .stock

    ; Both conversions must round to nearest with masked exceptions.
    ; 32768 is a power of two. Subnormals round to zero even with DAZ.
    ; Overflow, infinities and NaNs convert to integer indefinite and
    ; saturate to -32768, as in the game's FISTP and clamp.
    sub esp, 8
    fnstcw [esp]
    stmxcsr [esp+4]
    movzx ecx, word [esp]
    and ecx, 0x0c3f
    cmp ecx, 0x003f
    jne .fallback
    mov ecx, [esp+4]
    and ecx, 0x7f80
    cmp ecx, 0x1f80
    jne .fallback
    push esi
    push edi
    mov edx, [ebp-4]               ; planar PCM
    mov esi, [edx]
    mov edi, [ebp+0xc]
    mov ecx, [ebp-0x10]            ; positive frames
    mov eax, 0x47000000            ; 32768.0f
    movd xmm3, eax
    shufps xmm3, xmm3, 0
    cmp dword [ebp-0x28], 1
    je .mono
    mov edx, [edx+4]
.stereo:
    cmp ecx, 4
    jb .stereo_tail
    movups xmm0, [esi]
    movups xmm1, [edx]
    mulps xmm0, xmm3
    mulps xmm1, xmm3
    cvtps2dq xmm0, xmm0
    cvtps2dq xmm1, xmm1
    movdqa xmm2, xmm0
    punpckldq xmm2, xmm1
    punpckhdq xmm0, xmm1
    packssdw xmm2, xmm0
    movdqu [edi], xmm2
    add esi, 16
    add edx, 16
    add edi, 16
    sub ecx, 4
    jnz .stereo
    jmp .done
.stereo_tail:
    movss xmm0, [esi]
    movss xmm1, [edx]
    unpcklps xmm0, xmm1
    mulps xmm0, xmm3
    cvtps2dq xmm0, xmm0
    packssdw xmm0, xmm0
    movd [edi], xmm0
    add esi, 4
    add edx, 4
    add edi, 4
    dec ecx
    jnz .stereo_tail
    jmp .done

.mono:
    cmp ecx, 4
    jb .mono_tail
    movups xmm0, [esi]
    mulps xmm0, xmm3
    cvtps2dq xmm0, xmm0
    packssdw xmm0, xmm0
    movq [edi], xmm0
    add esi, 16
    add edi, 8
    sub ecx, 4
    jnz .mono
    jmp .done
.mono_tail:
    movss xmm0, [esi]
    mulss xmm0, xmm3
    cvtss2si eax, xmm0
    movd xmm0, eax
    packssdw xmm0, xmm0
    movd eax, xmm0
    mov [edi], ax
    add esi, 4
    add edi, 2
    dec ecx
    jnz .mono_tail
.done:
    ; XMM0..3 are volatile across the surrounding calls. Restore the
    ; caller's MXCSR including sticky flags before the original tail.
    pop edi
    pop esi
    ldmxcsr [esp+4]
    add esp, 8
    jmp 0x403c81
.fallback:
    add esp, 8
.stock:
    mov dword [ebp-0xc], 0
    jmp 0x403bd9
