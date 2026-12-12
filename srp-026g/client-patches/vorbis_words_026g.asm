BITS 32
section .text
global vorbis_store_decode_word

; Here EDI is the canonical code and ESI its length (1..32). The original
; _make_words returned the low length bits reversed; vorbis_book_init_decode
; reversed all 32 bits for sorting. Their composition left-aligns EDI.
vorbis_store_decode_word:
    mov ecx, esi
    neg ecx                 ; x86 masks the shift to 5 bits, including length 32
    mov eax, edi
    shl eax, cl
    mov [ebx], eax
    add ebx, 4
    mov edx, esi
    jmp 0x67d1f             ; marker update, EDI still the unshifted code
