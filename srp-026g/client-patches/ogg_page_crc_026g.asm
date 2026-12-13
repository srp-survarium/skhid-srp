; Patch 383. ogg_page_checksum_set, called with EAX = ogg_page*.
; Keep the game's checksum comparison and rejection of damaged pages.
bits 32
section .text

global ogg_page_crc
ogg_page_crc:
    push edi
    mov edi, eax
    xor edx, edx
    cmp edi, edx
    je .empty
    push ebx
    push ebp
    push esi
    mov esi, [edi]
    mov dword [esi+22], edx
    xor eax, eax
    mov ecx, [edi+4]
    call .part
    mov esi, [edi+8]
    mov ecx, [edi+12]
    call .part
    mov ecx, [edi]
    jmp 0x34545a                ; original writes the four bytes and returns
.empty:
    pop edi
    ret

; EAX running checksum, ESI bytes, ECX signed length. No read across an
; end, even for the last, partial word of either half of the page.
%macro lookup 4
    movzx edx, %4
    %1 %2, [.tables + 1024*%3 + edx*4]
%endmacro
.part:
    test ecx, ecx
    jle .done
    push edi
    mov edi, ecx
    cmp edi, 8
    jb .tail
align 16
.eight:
    bswap eax
    xor eax, [esi]              ; fold the previous remainder into bytes 0..3
    mov ecx, [esi+4]
    lookup mov, ebx, 7, al
    lookup mov, ebp, 3, cl
    lookup xor, ebx, 6, ah
    lookup xor, ebp, 2, ch
    shr eax, 16
    shr ecx, 16
    lookup xor, ebx, 5, al
    lookup xor, ebp, 1, cl
    lookup xor, ebx, 4, ah
    lookup xor, ebp, 0, ch
    mov eax, ebx
    xor eax, ebp
    add esi, 8
    sub edi, 8
    cmp edi, 8
    jae .eight
    test edi, edi
    jz .end
.tail:
    mov edx, eax
    shr edx, 24
    xor dl, [esi]
    shl eax, 8
    xor eax, [.tables + edx*4]
    inc esi
    dec edi
    jnz .tail
.end:
    pop edi
.done:
    ret

; Generate the non-reflected Ogg polynomial tables at assembly time.
; Slice zero is the game's table at 0x91D610. Each next slice advances
; its predecessor by one zero byte, by linearity of the CRC recurrence.
section .rodata align=64
.tables:
%assign i 0
%rep 256
    %assign crc%[i] (i << 24)
    %assign i i + 1
%endrep
%rep 8
    %assign i 0
    %rep 256
        %assign v crc%[i]
        %rep 8
            %assign v ((v << 1) & 0xffffffff) ^ (0x04c11db7 * (v >> 31))
        %endrep
        dd v
        %assign crc%[i] v
        %assign i i + 1
    %endrep
%endrep
