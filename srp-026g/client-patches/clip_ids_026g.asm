; Patch 392: a world saves an animation interval's clip id in 11 bits, not 10
; (rust/patches/src/clip_ids.toml's `code` hooks; ../docs/notes/saved_mixing_tree.md).
;
; A player's mixing tree holds each of its nodes' intervals (animation_interval,
; 14h bytes: +0 the clip, +8 its id); the id is the clip pair's rank among the
; pairs the match's animations registry numbered (animations_registry::actualize
; 0x2EF280), so below the 0x800 entries of the registry's pool. A world saves it
; in n_ary_tree_serializer::visit (0x3968C0: mov eax,[ebx+8] / push eax / mov
; eax,0Ah / call append 0x396180, EBX the interval) and loads it in
; anim_read_node_record (0x3A8F40: mov eax,0Ah / call the bit reader 0x3A8980).
; Ten bits hold 1,024 ids: past them append logs "value - bits[10]" and writes
; the id's low bits, another clip in every game that loads the world. Both take
; CLIP_ID_BITS here, room for every id the pool can number. An id past it (no
; registered pair's: the lookup's 0FFFFh for a pair nobody registered,
; animation-ids.md) is no id the field can hold: the save calls patch 392's
; entry, which stops the game with the clip's name before anything is written.
; world-frame's CLIP_ID_BITS is the same width (the world check's walk).
; check_clip_ids_026g.py runs both in the original and the build.
BITS 32
section .text
global clip_ids_save, clip_ids_load
extern clip_ids_on_past_field        ; patch 392's entry (cdecl: the interval); never returns

%define CLIP_ID_BITS    11
%define APPEND          0x396919     ; visit's call of append (the value pushed, EAX its bits, EDI the serializer)
%define READ            0x3A8F7B     ; anim_read_node_record's call of the bit reader (EAX the bits)

clip_ids_save:                       ; the jump from 0x396910, EBX the interval
    mov eax, [ebx+8]
    cmp eax, 1 << CLIP_ID_BITS
    jae .past
    push eax
    mov eax, CLIP_ID_BITS
    jmp APPEND
.past:
    push ebx
    call clip_ids_on_past_field
    ud2                              ; it does not return

clip_ids_load:                       ; the jump from 0x3A8F76
    mov eax, CLIP_ID_BITS
    jmp READ
