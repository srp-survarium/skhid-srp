; Patch 410: the pixel program's textures sent in runs of slots, without the
; memset (rust/patches/src/texture_apply.toml's `code` hook).
;
; vostok::render::textures_handler<1>::apply (0x3D5C90; stdcall, the handler
; on the stack, ret 4) is called only by backend::flush (0x3C91B0), when the
; pixel program's texture list changed (backend +6Dh). The handler (backend
; +1720h): +0 the list, +4 the first entry to send, +8 the end of the changed
; range, +0Ch 128 views, +20Ch the views sent (written, read by nobody). The
; game memsets the 128 views, fill_changes_buffer (0x3D6B10) writes the
; entries [first, count) (the list's view, or 0) and gives the list's size,
; then for each entry of [first, count - first) that is not 0 it calls
; PSSetShaderResources(i, 1, &views[i]) and stores the view at +20Ch; +4 and
; +8 become 0.
;
; Here the same calls are made in runs: one PSSetShaderResources(first, n,
; &views[first]) for each run of consecutive entries that are not 0 binds the
; same views to the same slots, in the same order, as n calls of one
; (d3d11.h). A 0 entry ends a run and is not sent, as in the game: a slot past
; the list, or a 0 in it, keeps what it had.
;
; Without the memset the 128 views still end as the game's: every entry the
; loop reads is one fill_changes_buffer has just written (+4 is 0 at every
; apply: set_overwrite 0x3D6960 keeps the smaller of it and a slot, every
; other writer writes 0), and past the list's size only entries the last
; apply's fill wrote can be other than 0 (the constructor, the handler reset
; 0x3D5BE0 and backend::flush_rt_views 0x1AE200 write zeros). +8 is at least
; the size of every list the handler held since: assign 0x3D6430 and
; backend::reset (0x11BA54) raise it to the old list's size and assign to the
; new one's, set_overwrite to its slot + 1 (its private list grows to that
; size); only apply and the handler reset make it 0. So zeroing the entries
; from the size to +8 leaves what the memset left.
bits 32
section .text

%include "engine_026g.inc"

%define DEVICE   0x2260478          ; the render device; its +180h the immediate context
%define CONTEXT  0x180
%define VIEWS    0x0C               ; the handler's 128 views
%define SENT     0x20C              ; the views sent, one per slot

global texture_apply
texture_apply:
    push ebx
    push ebp
    push esi
    push edi
    mov ebx,[esp+20]                ; the handler
    lea esi,[ebx+VIEWS]
    lea eax,[esp+20]                ; the count, over the argument as in the game
    push eax
    push esi
    push ebx
    call engine_fill_ps_texture_views
    mov ebp,[esp+20]                ; the list's size
    mov ecx,[ebx+8]
    sub ecx,ebp
    jle .filled
    lea edi,[esi+ebp*4]             ; the last fill's entries past this one's: 0
    xor eax,eax
    rep stosd
.filled:
    mov edi,[ebx+4]                 ; i, from the first entry
    sub ebp,edi                     ; to count - first, the game's bound
.next:
    cmp edi,ebp
    jge .done
    cmp dword [esi+edi*4],0
    jne .run
    inc edi
    jmp .next
.run:
    lea edx,[edi+1]
.extend:
    cmp edx,ebp
    jge .send
    cmp dword [esi+edx*4],0
    je .send
    inc edx
    jmp .extend
.send:
    push edx                        ; the run's end, past the call
    lea eax,[esi+edi*4]
    push eax                        ; its views
    sub edx,edi
    push edx                        ; how many
    push edi                        ; its first slot
    mov eax,[DEVICE]
    push dword [eax+CONTEXT]
    call engine_context_ps_set_shader_resources
    add esp,16
    pop edx
.sent:
    mov eax,[esi+edi*4]
    mov [esi+edi*4+SENT-VIEWS],eax
    inc edi
    cmp edi,edx
    jl .sent
    jmp .next                       ; a 0 entry, or the end
.done:
    xor eax,eax
    mov [ebx+8],eax
    mov [ebx+4],eax
    pop edi
    pop esi
    pop ebp
    pop ebx
    ret 4
