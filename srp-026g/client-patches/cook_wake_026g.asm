; Patch 402 (build 2777): a resource sent to the resources thread to create wakes that thread
; (rust/patches/src/cook_wake.toml; docs/notes/performance-026g.md, "The resources thread woken
; for what it is to create").
;
; resources_manager::add_resource_to_create (0x1030C0) hands a query whose data is ready to its
; cook's creation thread. The cooker's goes on the manager's list and SetEvent wakes the cooker
; (0x1030FD). Any other thread's goes on that thread's own to_create_resource (its
; thread_local_data+60h, 0x103118) and nothing wakes it. The resources thread creates textures,
; binary configs, skeletons and collision (their cooks' creation thread) and sleeps up to 300 ms
; between its turns (engine_world::resources_thread 0x1BD10, the wait at 0x1BE2A). Many of these
; are sent to create from its own turn after it has dispatched that list (resources_thread_tick
; 0xF93E0: a file the cooker decompressed, the allocation lists), or from another thread: each
; waited for its next turn, up to 300 ms, before its creation began.
;
; cook_wake_queued (0x103125, after the creation thread's thread_local_data was found): the push,
; then that thread woken as the manager's other hand-offs wake it (wakeup_thread_by_id_if_needed
; 0xF84D0: the resources thread's event or the cooker's; nothing for another thread, which
; dispatches its lists every frame). Woken after the push, so the turn it starts sees the query.
bits 32
section .text

%include "engine_026g.inc"

%define LIST_PUSH 0xF8A40       ; a query list's push_back: esi the list, [esp+4] the query (ret 4)
%define MANAGER 0x1B3A2A0       ; the resources manager
%define BACK 0x10312E           ; add_resource_to_create's pop edi / pop esi / ret

global cook_wake_queued
cook_wake_queued:               ; eax the creation thread's thread_local_data, esi the query
    push dword [eax + 260h]     ; its thread's id (the key of the manager's map of them)
    push esi
    lea esi, [eax + 60h]        ; its to_create_resource
    call LIST_PUSH
    push MANAGER
    call engine_wakeup_thread_by_id
    add esp, 8
    jmp BACK
