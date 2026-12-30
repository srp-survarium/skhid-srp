; Patch 427: the albedo target (13) with two views of its texels. A draw that
; replaces them writes linear colour through the sRGB view, the target's own
; (+14h), and every reader gets it linear. A draw that blends into them (the
; deferred decals, the materials with draw_to_gbuffer) blends the texels as
; they are stored, through the UNORM view at +10h: through an sRGB view the
; card blends linear light, where a stain's factor darkens far less. +10h is
; an interface render_target::destroy (0x3D25C0) releases with the others and
; no colour target of the game's has; the constructor (0x3BFA3F) zeroes it.
;
; Both sites are in render_target::create (0x3D1ED0). Target 13 is the one
; target of R8G8B8A8_TYPELESS, the format that lets a texture have both views.
bits 32
section .text
global srgb_albedo_target_views
global srgb_albedo_shader_view

R8G8B8A8_TYPELESS equ 27
R8G8B8A8_UNORM equ 28
R8G8B8A8_UNORM_SRGB equ 29
RTV_DIMENSION_TEXTURE2D equ 4
; ID3D11Device::CreateRenderTargetView
CREATE_RENDER_TARGET_VIEW equ 0x24
; vostok::render::render_target
TARGET_STORED_VIEW equ 0x10
TARGET_VIEW equ 0x14
TARGET_TEXTURE equ 0x1C
TARGET_FORMAT equ 0x28

; 0x3D2464, before the game's CreateRenderTargetView: EAX the device, EDX its
; methods, EBX where the new texture is kept, ECX the view's description (0:
; the texture's own format), EBP the target.
srgb_albedo_target_views:
    mov edx, [edx + CREATE_RENDER_TARGET_VIEW]
    lea esi, [ebp + TARGET_VIEW]
    cmp dword [ebp + TARGET_FORMAT], R8G8B8A8_TYPELESS
    jne .create
    push eax
    push edx
    lea ecx, [ebp + TARGET_STORED_VIEW]
    push ecx
    push stored
    push dword [ebx]
    push eax
    call edx
    mov ecx, eax
    pop edx
    pop eax
    test ecx, ecx
    js .refused
    mov ecx, linear
.create:
    jmp 0x3D246A
.refused:
    jmp 0x3D2476                    ; the game's own report of a view it could not make

; 0x3D255E, the arguments of set_hw_texture (0x3D0D70): no view given, whether
; the texture is read as sRGB (0x3D0A80), 0, 0. EBP is the target's texture
; place, EAX and EDX hold the call's other two.
srgb_albedo_shader_view:
    xor ecx, ecx
    cmp dword [ebp - TARGET_TEXTURE + TARGET_FORMAT], R8G8B8A8_TYPELESS
    sete cl
    push 0
    push ecx
    push 0
    jmp 0x3D2564

section .rodata
align 4
; D3D11_RENDER_TARGET_VIEW_DESC, mip 0
stored: dd R8G8B8A8_UNORM, RTV_DIMENSION_TEXTURE2D, 0, 0, 0
linear: dd R8G8B8A8_UNORM_SRGB, RTV_DIMENSION_TEXTURE2D, 0, 0, 0
