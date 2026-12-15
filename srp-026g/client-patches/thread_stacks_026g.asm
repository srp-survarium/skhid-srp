BITS 32
section .text
global thread_stack_size

; Patch 128: an engine thread's stack (README "Engine threads: 2 MiB stacks, the task pool's 1 MiB").
; threading::spawn (0xE3770) gave every thread it starts one fixed size, `mov edx,800000h` at
; 0xE37BA, handed by spawn_internal (0xE0930) to CreateThread with flags 0 (committed). Now the
; task pool's threads, spawn called from thread_pool::initialize (its call at 0xFC4F1), get 1 MiB;
; every named thread (splash, sound, network, logic, hdd, dvd, res_man, res_cook, process
; termination, the watchers) keeps 2 MiB: the grass cook alone takes 16 bytes of stack a grass
; instance on a resource thread (grass_cook::on_layers_loaded 0x12A820, 120,000 instances).
; At the site spawn's frame is 3Ch of locals and three pushes, so its return address is at
; [esp+48h], [esp+4Ch] here. EDX the size; the flags change (the next instructions, `mov ecx,edi`
; and the call of spawn_internal, read none).

TASK_POOL_SPAWN_RETURN equ 0xfc4f6      ; thread_pool::initialize, after its call of spawn
NAMED_THREAD_STACK equ 0x200000
TASK_THREAD_STACK equ 0x100000

thread_stack_size:
    mov edx, NAMED_THREAD_STACK
    cmp dword [esp+0x4c], TASK_POOL_SPAWN_RETURN
    jne .named
    mov edx, TASK_THREAD_STACK
.named:
    ret
