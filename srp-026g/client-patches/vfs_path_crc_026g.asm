; Patch 355 (rust/patches/src/vfs_path_crc.toml's `code` hook).
; vostok::fs_new::path_crc32, 0x41fb0. VFS lookups and mounts pass a
; complete virtual path with seed zero, or a component with its parent's
; checksum. EDI = bytes, EAX = seed, entry [esp+4] = byte length (caller
; pops it). The original signed comparison treats a nonpositive length as
; empty. Read exactly that many bytes, including embedded NUL, and skip
; both path separators. The game expects its lazy shared table initialized
; even for an empty path. Preserve EBX, ESI, EDI, EBP and the caller's stack;
; return the checksum in EAX. ECX, EDX and flags are volatile.
bits 32
section .text

extern engine_initialize_path_crc_table
%define CRC_TABLE 0x225fd68     ; 256 reflected CRC-32 words, initialized by the game

global vfs_path_crc
vfs_path_crc:
    push ebx
    push esi
    push edi
    push ebp
    push eax
    call engine_initialize_path_crc_table
    pop eax
    call .reverse
    mov ebx,eax
    mov esi,edi
    mov ebp,[esp+20]
    test ebp,ebp
    jle .end
.word:
    cmp ebp,4
    jb .byte
    mov edi,[esi]

    ; (x - 0x01010101) & ~x & 0x80808080 detects a zero byte.
    ; Test equality to each separator before feeding a whole little-endian word.
%macro if_separator 1
    mov eax,edi
    xor eax,%1
    lea edx,[eax-0x01010101]
    not eax
    and eax,edx
    test eax,0x80808080
    jnz .byte
%endmacro
    if_separator 0x2f2f2f2f
    if_separator 0x5c5c5c5c

    xor edi,ebx
    mov eax,edi
    movzx edx,al
    movzx ecx,ah
    mov ebx,[slice3+4*edx]
    xor ebx,[slice2+4*ecx]
    shr eax,16
    movzx edx,al
    movzx ecx,ah
    xor ebx,[slice1+4*edx]
    xor ebx,[CRC_TABLE+4*ecx]
    add esi,4
    sub ebp,4
    jnz .word
    jmp .end

.byte:
    ; A short tail or a window containing a separator. Advance one byte
    ; and read only within the span, including at a guard page.
    movzx edx,byte [esi]
    cmp dl,0x2f
    je .next
    cmp dl,0x5c
    je .next
    xor dl,bl
    shr ebx,8
    xor ebx,[CRC_TABLE+4*edx]
.next:
    inc esi
    dec ebp
    jnz .word
    jmp .end
.end:
    mov eax,ebx
    pop ebp
    pop edi
    pop esi
    pop ebx
.reverse:
    mov edx,eax
    shr eax,1
    and edx,0x55555555
    and eax,0x55555555
    lea eax,[eax+edx*2]
    mov edx,eax
    shr eax,2
    and edx,0x33333333
    and eax,0x33333333
    lea eax,[eax+edx*4]
    mov edx,eax
    shr eax,4
    and edx,0x0f0f0f0f
    and eax,0x0f0f0f0f
    shl edx,4
    or eax,edx
    bswap eax
    ret

; One table entry is one byte's reflected CRC followed by 1, 2 or 3
; zero bytes. Generate the 3 KiB once at assembly time, in read-only
; storage shared by every caller.
section .rodata align=64
%macro slice_table 2
%1:
    %assign crc_byte 0
    %rep 256
        %assign crc_value crc_byte
        %rep (8 * (%2 + 1))
            %if (crc_value & 1)
                %assign crc_value ((crc_value >> 1) ^ 0xedb88320)
            %else
                %assign crc_value (crc_value >> 1)
            %endif
        %endrep
        dd crc_value
        %assign crc_byte (crc_byte + 1)
    %endrep
%endmacro

slice_table slice1,1
slice_table slice2,2
slice_table slice3,3
