; Count physical pocket items, including passive boosters which the quick-key
; walk skips. MatchKit packs the held pockets before the native container range.
bits 32
section .text
global tank_place_count_item
tank_place_count_item:
    cmp edi, 3
    jne .count
    movzx ecx, byte [ebp + 0x16c]   ; allocated containers, even when empty
    push eax
    push edx
    lea eax, [ebp + 0x10c + 13*4]
    mov edx, 6
.pocket:
    cmp eax, [ebp + 0x168]         ; container contents are counted by the range
    je .capacity
    cmp dword [eax], 0
    je .next
    inc ecx
.next:
    add eax, 4
    dec edx
    jnz .pocket
.capacity:
    cmp ecx, 6
    pop edx
    pop eax
    jae 0x2fe837
.count:
    mov ecx, ebx
    inc ebx
    cmp ecx, [esp + 0x18]
    jmp 0x2fe835
