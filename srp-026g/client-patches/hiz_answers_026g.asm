; Stateless stores in stage_visibility::occlusion_culling. A visible
; answer is AL = 0. Keep the point/spot streak in light_occlusion.rs.
bits 32
section .text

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

; Patch 213. The world depth cannot hide a surface drawn over the world.
; Test the same two foreground bytes as render_forward_models. A surface
; without a model uses its own byte. EAX is replaced by the second stolen
; instruction, so it can also hold the model pointer.
global hiz_model_answer
hiz_model_answer:
    pushfd
    test al, al
    jz .visible
    cmp byte [ecx+0x63], 0
    jne .visible
    mov eax, [ecx+0x3c]
    test eax, eax
    jz .occluded
    cmp byte [eax+0x114], 0
    jne .visible
.occluded:
    mov al, 1
    jmp .store
.visible:
    mov al, 0
.store:
    popfd
    mov [ecx+0x61], al
    mov eax, [edi]
    jmp 0x1b7abc
