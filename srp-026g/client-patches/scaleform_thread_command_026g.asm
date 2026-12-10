; A queued Scaleform ThreadCommand stays alive until the renderer disposes of
; its bound callback (including disposal without execution).
bits 32
section .text
extern engine_thread_command_add_ref
extern engine_thread_command_release

global scaleform_thread_command_bind
scaleform_thread_command_bind:
    ; EBX is a newly constructed functor_command. Only successful allocations
    ; reach this site. The temporary boost::bind still borrows the pointer.
    mov ecx, [ebx + 0x68]              ; final function_buffer's third word
    call engine_thread_command_add_ref
    mov dword [ebx + 0x58], owned_table ; clear Boost's trivial-copy tag
    lea esi, [ebx + 0x78]              ; displaced empty on_defer construction
    lea ecx, [esp + 0x20]
    jmp 0x1fdfd

align 4
owned_table:
    dd manage, 0x20dd0                 ; stock invocation of the bound method

; Boost function manager: (source buffer, destination buffer, operation).
; A clone gains a reference. A move transfers the existing one. The stock
; manager already copies the binding and implements both type queries.
manage:
    mov eax, [esp + 12]
    cmp eax, 2                         ; destroy_functor
    je .destroy
    test eax, eax                      ; clone_functor
    jnz .stock
    mov ecx, [esp + 4]
    mov ecx, [ecx + 8]
    call engine_thread_command_add_ref
.stock:
    jmp 0x20da0
.destroy:
    mov ecx, [esp + 4]
    mov ecx, [ecx + 8]
    jmp engine_thread_command_release
