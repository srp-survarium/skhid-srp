; Patch 388. ogg_utils::decompress receives a 32-bit sample offset.
; Build the original arguments on both paths. The caller drops all three
; at 0x660E7 and overwrites the result before the first read.
bits 32
section .text

global vorbis_refill
vorbis_refill:
    mov ecx, [eax]
    xor edi, edi
    push edi
    push ecx
    push edx

    ; Keep initial positioning, rewinds, chained files and partially
    ; opened streams on the original path. Several voices can share this
    ; decoder, so compare its current 64-bit cursor on every refill.
    test ecx, ecx
    jz .seek
    cmp dword [edx+4], 0           ; seekable
    je .seek
    cmp dword [edx+0x34], 1       ; links
    jne .seek
    cmp dword [edx+0x58], 4       ; INITSET, with synthesis state
    jne .seek
    cmp [edx+0x50], ecx           ; the same two words ov_pcm_tell reads
    jne .seek
    cmp [edx+0x54], edi
    jne .seek
    xor eax, eax
    jmp 0x660e4
.seek:
    jmp 0x660df
