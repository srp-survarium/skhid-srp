; Patch 264. Only the ownership of the compound mesh ray walk's initial
; array changes. Its ordinary traversal and its heap growth remain stock.
bits 32
section .text

FRAME_SIZE       equ 0x84
ENTRIES          equ 128
; ESP is the bottom of the stock frame after three callee-saved pushes.
LOCAL_ARRAY      equ FRAME_SIZE + 3*4

global compound_ray_frame
compound_ray_frame:
    push ebp
    mov ebp, esp
    and esp, -16
    sub esp, FRAME_SIZE + 4*ENTRIES
    jmp 0xa54ac

global compound_ray_local
compound_ray_local:
    ; Finish the stock length calculation at 0xA5600..0xA5616, with the
    ; original operands and order (EDX and ECX are scratch).
    movss xmm0, [esp + 0x10]
    movss xmm2, [esp + 0x1c]
    mulss xmm0, xmm4
    mulss xmm2, xmm5
    addss xmm0, xmm2
    mulss xmm1, xmm3
    addss xmm0, xmm1
    movss [esp + 0x2c], xmm0
    mov dword [esp + 0x14], ENTRIES - 2
    mov dword [esp + 0x64], ENTRIES
    lea edi, [esp + LOCAL_ARRAY]
    jmp 0xa5653                         ; put the root in slot 0

global compound_ray_grown
compound_ray_grown:
    ; The stock allocator has returned a new block in EBX. When the old
    ; array was local, all 128 entries were initialized: the grow happens
    ; after popping one of 128 pending nodes. Copy them and skip its free.
    lea ecx, [esp + LOCAL_ARRAY]
    cmp edi, ecx
    jne .from_heap
    push esi
    mov esi, edi
    mov edi, ebx
    mov ecx, ENTRIES
    rep movsd
    pop esi
    jmp 0xa5863
.from_heap:
    mov ecx, edi                         ; displaced copy setup
    sub ecx, ebx
    mov [esp + 0x30], ecx
    jmp 0xa582a

global compound_ray_done
compound_ray_done:
    ; This site displaced inc [gNumAlignedFree]. Its original operand's PE
    ; relocation is removed by the patcher. Count only real heap frees.
    lea eax, [esp + LOCAL_ARRAY]
    cmp edi, eax
    je 0xa58e0
    call .here
.here:
    pop eax
    inc dword [eax + 0x1f1d390 - .here] ; image-relative, like the stock operand after loading
    jmp 0xa58d6
