; Patch 415. loose_ptr_base::loose_ptr_base (0x70B20) makes the holder
; that loose_ptr_data::destroy frees when a sensor outlives the object.
; The latter needs three words (object, references, allocator), including
; on the last release from collision_sensor at 0x309498.
BITS 32
section .text
global physics_holder_size, physics_holder_init

physics_holder_size:
    mov eax, [edx+10h]              ; the allocating method
    push byte 12
    jmp 0x70B3E                     ; mov ecx,esi / call eax

physics_holder_init:                ; non-null result, [eax] already names the object
    mov dword [eax+4], 0
    mov [eax+8], esi                ; the same allocator the caller keeps in the owner
    jmp 0x70B4F                     ; publish the holder and count the owner's reference
