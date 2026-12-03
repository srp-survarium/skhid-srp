; btDbvt::collideTV for compound convex sweeps. ESP after the saved
; registers addresses the same locals as in the original aligned frame.
bits 32
section .text
CAPACITY      equ 64
STOCK_LOCALS  equ 0x64
LOCAL_ARRAY   equ STOCK_LOCALS + 3*4

global compound_sweep_enter
compound_sweep_enter:
    push ebp
    mov ebp, esp
    and esp, -16
    sub esp, STOCK_LOCALS + 4*CAPACITY
    push ebx
    push esi
    push edi
    movups xmm0, [eax]               ; the caller's query AABB
    movups xmm1, [eax + 16]
    movaps [esp + 0x50], xmm0
    movaps [esp + 0x60], xmm1
    lea edi, [esp + LOCAL_ARRAY]
    mov edx, CAPACITY
    mov ebx, 1
    jmp 0xa5949                      ; record array/capacity, push the root

global compound_sweep_spill
compound_sweep_spill:
    ; The stock loop has copied the full old array. Only pushing child 1
    ; can overflow: the preceding pop left a slot for child 0.
    mov eax, [esp + 0x48]
    lea ecx, [esp + LOCAL_ARRAY]
    cmp eax, ecx
    je 0xa5ab2                       ; adopt the new heap block
    test eax, eax
    jmp 0xa5aa0                      ; stock null check, counter and free

global compound_sweep_done
compound_sweep_done:
    lea eax, [esp + LOCAL_ARRAY]
    cmp edi, eax
    je 0xa5afa                       ; return with the stock register restores
    call .here
.here:
    pop eax
    inc dword [eax + 0x1f1d390 - .here] ; displaced, image-relative free counter
    jmp 0xa5af0                      ; stock free of EDI
