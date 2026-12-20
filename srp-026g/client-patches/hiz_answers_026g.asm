; Stateless stores in stage_visibility::occlusion_culling. A visible
; answer is AL = 0. Keep the point/spot streak in light_occlusion.rs.
bits 32
section .text
%include "first_person_026g.inc"

global hiz_probe_answer
hiz_probe_answer:
    mov al, 0
    mov [ecx+0x384], al
    jmp 0x1b81e9

global hiz_ambient_light_answer
hiz_ambient_light_answer:
    mov al, 0
    mov [ecx+0xa4], al
    jmp 0x1b8049

; Patch 213. The world depth cannot hide a surface drawn over the world
; (first_person_026g.inc). EAX is replaced by the second stolen
; instruction, so it can also hold the model pointer.
global hiz_model_answer
hiz_model_answer:
    pushfd
    test al, al
    jz .visible
    JUMP_IF_FIRST_PERSON ecx, eax, .visible
    mov al, 1
    jmp .store
.visible:
    mov al, 0
.store:
    popfd
    mov [ecx+0x61], al
    mov eax, [edi]
    jmp 0x1b7abc

; Patch 431. This instance's previous index can outlive its visibility.
; Keep EAX and the flags, including on the never-queried path.
global hiz_particle_answer
hiz_particle_answer:
    mov byte [esi+0x188], 0
    jmp 0x1b851c
