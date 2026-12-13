; A render surface drawn in the first-person pass, after the world and over
; it: its own foreground byte (render_surface_instance +63h) or its model's
; (+3Ch, model_instance +114h) is set; a surface without a model goes by its
; own. render_forward_models' test (0x1AB412..0x1AB433), the fields are
; fields_026g.tsv's; vostok/occlusion.rs `Drawn::of_surface` is the same
; test in Rust.
;
; JUMP_IF_FIRST_PERSON surface, scratch, target
;   Jumps to target for a first-person surface, else goes on. scratch is
;   clobbered; the flags are not kept.
%macro JUMP_IF_FIRST_PERSON 3
    cmp byte [%1+0x63], 0
    jne %3
    mov %2, [%1+0x3c]
    test %2, %2
    jz %%world
    cmp byte [%2+0x114], 0
    jne %3
%%world:
%endmacro
