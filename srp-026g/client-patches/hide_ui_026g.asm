; Patch 62 (build 2777): one key hides the whole interface and shows it again,
; in a match and in the lobby, for screenshots. The key is the game's own
; action toggle_replay_ui (19h, F11 by default; action table entry 0xA74CA8,
; kinds 5), which in the original only shows and hides the replay viewer's
; controls: in a match and in the lobby it did nothing. The arena's blocks
; hide_ui.code and hide_ui.state (link_026g.py links them; patch_026g.py's
; HIDE_UI_HOOKS call and jump to the three entries by their names).
; client_patch.md section 3.54; the rules: ../docs/notes/hide-ui-key.md.
;
; The match. The game world's on_keyboard_action (0x25CD00) asks the key
; binder for the key's action of kind 1 (0x25CD5F) and switches on actions
; 11h..19h (0x25CE1C, the table 0x25CF30): 19h goes to 0x25CED1, which takes
; the handler ([esp+10h]) and does nothing without the replay's movie (the
; handler's +18h, the hud's +14h; a match has none). There, without that
; movie, the hud movie ([[hud+8]+108h]+4) is asked root.interface_hidden and
; both it and the player icons' movie ([[hud+10h]+108h]+4) get
; root.hide_interface(not that): each hides its root, its whole interface
; (the hud, the crosshair, the minimap, the kits, the death screen and the
; markers over heads; the hud's screen effects are beside it and stay). The movies go on running (not the game world's
; show_ui, 0x1F95F0, whose hidden movies stand still and play what came
; meanwhile at once when shown): what happens while hidden plays out unseen.
; The kits before the start and the death screen too: the start, a death
; and a respawn keep the state (the owner, 2026-10-24; keys 1 to 3 still pick
; a kit, patch 58). A new match starts shown: the movies are the last
; match's, and the hud's initialize_match (0x234880) invokes the hud movie's
; root.reset (its call at 0x234AE8, ebp the hud), which shows the hud
; (HUD.reset); there the player icons' movie gets root.hide_interface(false)
; after it. The key is not taken (0x25CF0D, al 0), as in the
; original.
;
; The lobby. lobby_menu::on_keyboard_action (0x26CB80) asks the key binder for
; the lobby's actions (kind 2) at 0x26CCD2 (eax the binder, edi 2, esi the
; key); the F keys never reach the lobby movie (its key map, 0x1FDF20, has
; none). When the key has no lobby action, the binder is asked again for kind
; 1; toggle_replay_ui invokes the lobby movie's root.toggle_interface (which
; hides it, or shows it, LobbyMenu.as), and the key is taken: the function
; returns at 0x26CCAE (al 1), as after a key the movie typed, and the movie
; never gets it. While the movie says its interface is hidden
; (root.interface_hidden), any other key goes to the movie with no action of
; the game (a window's key, F6's Play at 0x26CDA2): the function goes on at
; 0x26CDD2, which hands the key to the movie and returns 0; the movie shows the
; interface and takes the key (its press and its release). Any other key, the
; interface shown, goes on as before.
;
; The controls options. The options' list of keys is a table of the game's,
; 28h rows of 68h bytes at 0xA9DB28 (static data: the action, the label's
; localization key, the group (2 game, 0 lobby, 1 chat), the type, then two
; buffer_strings, the key being set and the key kept, each three pointers
; into its own 32-byte buffer), read by six functions of game_options
; (0x201150, 0x201248, 0x2013BF, 0x201A19, 0x201D05, 0x201F2B: the keys
; sent to the movie, a key set, a conflict, the movie's rows, the keys
; read from the binder, the keys applied with the console's bind/unbind),
; each counting 28h rows. A key set for an action without a row is kept
; nowhere (0x2013A0 finds no row) and never applied. `controls` below is that
; table again, the same 40 rows (each row's pointers its own; push-to-talk's
; alone changed, to the game group and a key that can be set), and rows of its
; own: toggle_replay_ui in the game group, labelled st_hide_interface_action
; (its text in client-patches/localization/*.tsv), patch 78's
; artefact (23h, default H, its default key in the moved action table's row,
; item_hotkeys_026g.asm), st_hold_artifact_action, patch 66's
; ptt_nearby (37h, default O, kind 8: its row in that table), the 10 m voice's
; push-to-talk, st_ptt_nearby_action, and ptt_all (5Bh, default I, kind 8),
; the radio to all's, st_ptt_all_action, patch 152's
; screenshot (1Ah, default F11) and screenshot_no_ui (1Bh, default F12),
; st_screenshot_action and st_screenshot_no_ui_action, and patch 149's
; sixteen (use_onyx .. use_next_medkit, no default key,
; labelled st_use_<item>_action), then the rows of later patches (the second
; sights, the reticles, the pump's, patch 611's and patch 632's);
; patch_026g.py points the six functions at it and makes their counts 48h (the
; game's 28h and its CONTROLS_ADDED). The rows stand in the order the options
; list them: the movie (Settings.as) puts each row in its group's list (game, lobby,
; chat) in the table's order, and nothing takes a row by its place (the movie,
; root.set_keybind and the six functions name a row by its action, user.cfg
; by the action's name). The binding is the binder's as any other:
; applied with `bind hide_interface <key>`, saved and read back by the
; binder's own bind command (its save 0x207450 writes every bound action).
;
; The action's name and key since patch 152: F11 is the screenshot's, so the
; action table's row of 19h (item_hotkeys_026g.asm's `actions`) is named
; hide_interface and its default key is F9. The new name is what moves the
; key for a player who had it: the old `bind toggle_replay_ui kF11` of a
; saved user.cfg names no action now and binds nothing (bind_key 0x207DC0
; returns on a name the table does not have), where the same name would have
; taken F11 back from the screenshot.
BITS 32
%include "engine_026g.inc"
global hide_ui_match, hide_ui_lobby, hide_ui_reset
global controls                    ; the options' controls, 63 rows (patch_026g.py's HIDE_UI_TABLE_REFS)
global controls_end                ; their end (the Rust hud_options' key bindings read the rows)
global ptt_nearby_action           ; the action table's row 37h's name (item_hotkeys_026g.asm's `actions`)
global ptt_all_action              ; and its row 5Bh's
global hide_interface_action, screenshot_action, screenshot_no_ui_action   ; the rows 19h, 1Ah and 1Bh's
section .text

%define REPLAY_TOGGLE 0x25CEDB     ; the case 19h after its replay test: the replay's controls
%define KEY_OTHER 0x25CF0D         ; on_keyboard_action's end: the key not taken (al 0)
%define LOBBY_TAKEN 0x26CCAE       ; lobby_menu::on_keyboard_action after a key the movie typed: al 1
%define LOBBY_TO_MOVIE 0x26CDD2    ; its last part: the key to the movie (0x1FDD70), al 0
%define HANDLER 0x10               ; the case's [esp+10h]: the game world's input handler
%define REPLAY_MOVIE 0x18          ; the handler's +18h: the hud's +14h, the replay's controls
%define HUD 4                      ; the handler's +4: the hud (game_world_ui)
%define HUD_MOVIE 8                ; the hud's movie holders: the hud's +8, the player icons' +10h
%define ICONS_MOVIE 0x10
%define GFX_BOOL 2                 ; a GFx value's type (+4): a bool (+8)
%define LOBBY_MOVIE 0x690          ; the lobby menu's movie holder: [[+690h]+108h]+4
%define NO_ACTION 0x49             ; the binder's answer for a key without an action
%define TOGGLE_UI 0x19             ; toggle_replay_ui
%define HOLD_ARTIFACT 0x23         ; artefact: unused by the game; patch 78 holds it with a quick-use key
%define PTT_NEARBY 0x37            ; serialize_player_state renamed by patch 66 (VOICE_ACTION), a chat key
%define PTT_ALL 0x5B               ; patch 66's push-to-talk of the radio to all, a chat key
%define SCREENSHOT 0x1A            ; torch and night_vision: unread by the game; patch 152's two keys
%define SCREENSHOT_NO_UI 0x1B
%define MATCH_KINDS 1              ; the kind the game world asks (0x25CD5F)

; The case of action 19h in on_keyboard_action, at 0x25CED1 (`mov esi,[esp+10h] /
; cmp dword [esi+18h],0 / jz 0x25CF0D`).
hide_ui_match:
    mov esi, [esp+HANDLER]
    cmp dword [esi+REPLAY_MOVIE], 0
    jne REPLAY_TOGGLE              ; a replay: its controls, as before
    lea edi, [esi+HUD]
    call hud_hidden
    cmp eax, -1
    je KEY_OTHER                   ; no hud movie
    xor eax, 1
    push eax
    call hide_hud
    add esp, 4
    jmp KEY_OTHER

; The hud's movie (edi the hud, ecx the holder's place in it): eax the movie or 0.
movie_of:
    mov eax, [edi+ecx]
    test eax, eax
    jz .out
    mov eax, [eax+0x108]
    test eax, eax
    jz .out
    mov eax, [eax+4]
.out:
    ret

; edi the hud: eax 1 when its movie says its interface is hidden, 0 when not,
; -1 without the movie. ebx, esi, edi and ebp kept.
hud_hidden:
    mov ecx, HUD_MOVIE
    call movie_of
    test eax, eax
    jz .none
    sub esp, 24                    ; the answer, a GFx value (a bool: nothing to release)
    xor edx, edx
    mov [esp], edx
    mov [esp+4], edx
    mov [esp+8], edx
    mov [esp+12], edx
    mov [esp+16], edx
    mov [esp+20], edx
    mov edx, esp
    push 0
    push 0
    push edx
    push interface_hidden
    push eax
    call engine_movie_invoke
    add esp, 20
    movzx eax, byte [esp+8]
    add esp, 24
    test eax, eax
    setnz al
    ret
.none:
    or eax, -1
    ret

; edi the hud, [esp+4] 1 to hide, 0 to show: root.hide_interface of the hud's
; movie and the player icons'. ebx, esi, edi and ebp kept.
hide_hud:
    push ebx
    mov ebx, [esp+8]
    mov ecx, HUD_MOVIE
    call .one
    mov ecx, ICONS_MOVIE
    call .one
    pop ebx
    ret
.one:
    call movie_of
    test eax, eax
    jz .skip
    sub esp, 24                    ; one GFx value: a bool
    xor edx, edx
    mov [esp], edx
    mov dword [esp+4], GFX_BOOL
    mov [esp+8], ebx
    mov [esp+12], edx
    mov [esp+16], edx
    mov [esp+20], edx
    mov edx, esp
    push 1
    push edx
    push 0
    push hide_interface
    push eax
    call engine_movie_invoke
    add esp, 20 + 24
.skip:
    ret

; initialize_match's Invoke of root.reset (0x234AE8): ecx the hud movie, the
; four arguments pushed (`ret 10h`), ebp the hud. The reset, then the hud and
; the icons shown (the reset shows the hud already).
hide_ui_reset:
    push edi
    mov edi, ebp
    push dword [esp+20]            ; the count
    push dword [esp+20]            ; the arguments
    push dword [esp+20]            ; the result
    push dword [esp+20]            ; the name
    push ecx
    call engine_movie_invoke
    add esp, 20
    push eax
    push 0
    call hide_hud
    add esp, 4
    pop eax
    pop edi
    ret 16

; lobby_menu::on_keyboard_action's call of get_binded_action (0x26CCD2): eax
; the binder, edi 2 (the lobby's kind), esi the key, [esp+4] the toggle's
; place; ebx the lobby menu; `ret 4`.
hide_ui_lobby:
    push eax                       ; the binder
    push dword [esp+8]             ; the toggle's place
    push esi
    push edi
    push eax
    call engine_binded_action      ; the lobby's own actions first
    add esp, 16
    pop ecx
    push eax                       ; the answer
    cmp eax, NO_ACTION
    jne .hidden
    sub esp, 4                     ; this answer's toggle: a place of ours, the function's left as it was
    mov edx, esp
    push edx
    push esi
    push MATCH_KINDS
    push ecx
    call engine_binded_action
    add esp, 20
    cmp eax, TOGGLE_UI
    jne .hidden
    call lobby_movie
    test eax, eax
    jz .hidden
    push 0                         ; no argument
    push 0
    push 0                         ; no result
    push toggle_interface
    push eax
    call engine_movie_invoke
    add esp, 20
    add esp, 4
    mov dword [esp], LOBBY_TAKEN   ; the key taken: the function returns 1, the movie never gets it
    ret 4
.hidden:                           ; the interface hidden: no action of the game (a window, F6's Play)
    call lobby_movie
    test eax, eax
    jz .answer
    sub esp, 24                    ; the answer, a GFx value (+4 its type, +8 a bool: nothing to release)
    xor edx, edx
    mov [esp], edx
    mov [esp+4], edx
    mov [esp+8], edx
    mov [esp+12], edx
    mov [esp+16], edx
    mov [esp+20], edx
    mov edx, esp
    push 0
    push 0
    push edx
    push interface_hidden
    push eax
    call engine_movie_invoke
    add esp, 20
    mov dl, [esp+8]
    add esp, 24
    test dl, dl
    jz .answer
    add esp, 4
    mov dword [esp], LOBBY_TO_MOVIE ; the movie gets the key, as a typed one: it shows the interface
    ret 4
.answer:
    pop eax
    ret 4

; The lobby menu's movie (ebx the lobby menu): [[+690h]+108h]+4, or 0.
lobby_movie:
    mov eax, [ebx+LOBBY_MOVIE]
    test eax, eax
    jz .out
    mov eax, [eax+0x108]
    test eax, eax
    jz .out
    mov eax, [eax+4]
.out:
    ret

section .rodata
toggle_interface:
    db "root.toggle_interface", 0
interface_hidden:
    db "root.interface_hidden", 0
hide_interface:
    db "root.hide_interface", 0

hide_interface_label:
    db "st_hide_interface_action", 0

hold_artifact_label:
    db "st_hold_artifact_action", 0

ptt_nearby_label:
    db "st_ptt_nearby_action", 0

ptt_all_label:
    db "st_ptt_all_action", 0

screenshot_label:
    db "st_screenshot_action", 0

screenshot_no_ui_label:
    db "st_screenshot_no_ui_action", 0

use_onyx_label:
    db "st_use_onyx_action", 0

use_spring_label:
    db "st_use_spring_action", 0

use_lifebone_label:
    db "st_use_lifebone_action", 0

use_bandages_label:
    db "st_use_bandages_action", 0

use_medkit_label:
    db "st_use_medkit_action", 0

use_military_medkit_label:
    db "st_use_military_medkit_action", 0

use_blackmarket_medkit_label:
    db "st_use_blackmarket_medkit_action", 0

use_science_medkit_label:
    db "st_use_science_medkit_action", 0

use_antitoxin_label:
    db "st_use_antitoxin_action", 0

use_painkiller_label:
    db "st_use_painkiller_action", 0

use_rgd5_label:
    db "st_use_rgd5_action", 0

use_rdgm_label:
    db "st_use_rdgm_action", 0

use_trap_label:
    db "st_use_trap_action", 0

use_oxygen_tank_label:
    db "st_use_oxygen_tank_action", 0

use_next_artefact_label:
    db "st_use_next_artefact_action", 0

use_next_medkit_label:
    db "st_use_next_medkit_action", 0

scope_next_label:
    db "st_srp_scope_next_action", 0
reticle_next_label:
    db "st_srp_reticle_next_action", 0
reticle_size_label:
    db "st_srp_reticle_size_action", 0
reticle_colour_label:
    db "st_srp_reticle_colour_action", 0
reticle_brighter_label:
    db "st_srp_reticle_brighter_action", 0
reticle_dimmer_label:
    db "st_srp_reticle_dimmer_action", 0
reticle_previous_label:
    db "st_srp_reticle_previous_action", 0
pump_weapon_label:
    db "st_kb_pump_weapon", 0
call_companion_label:
    db "st_srp_call_companion_action", 0
night_vision_label:
    db "st_srp_night_vision_action", 0

; A row of the controls: the action, its label's key, the group, the type, and
; two empty buffer_strings (begin, end, the buffer's end; 32 bytes).
%macro CONTROL 4
%%row:
    dd %1, %2, %3, %4
    dd %%row + 0x1C, %%row + 0x1C, %%row + 0x3C
    times 32 db 0
    dd %%row + 0x48, %%row + 0x48, %%row + 0x68
    times 32 db 0
%endmacro

section .data
align 4
controls:                          ; the rows in the order the options list them (each group its own list)
    ; movement
    CONTROL 0x0B, 0x9FCB98, 2, 1   ; st_move_forward_action
    CONTROL 0x0C, 0x9FCB80, 2, 1   ; st_move_backward_action
    CONTROL 0x0D, 0x9FCB68, 2, 1   ; st_left_strafe_action
    CONTROL 0x0E, 0x9FCB50, 2, 1   ; st_right_strafe_action
    CONTROL 0x04, 0x9FCC70, 2, 1   ; st_jump_action
    CONTROL 0x05, 0x9FCC5C, 2, 1   ; st_crouch_action
    CONTROL 0x06, 0x9FCC44, 2, 1   ; st_crouch_toggle_action
    CONTROL 0x07, 0x9FCC00, 2, 1   ; st_sprint_action
    CONTROL 0x08, 0x9FCC14, 2, 1   ; st_sprint_toggle_action

    ; the weapon
    CONTROL 0x26, 0x9FCAD0, 2, 1   ; st_weapon_fire_action
    CONTROL 0x28, 0x9FCAA0, 2, 1   ; st_weapon_aim_action
    CONTROL 0x29, 0x9FCC2C, 2, 1   ; st_aim_toggle_action
    CONTROL 0x5A, scope_next_label, 2, 1   ; st_srp_scope_next_action (Y): patch 206's second sight switch
    CONTROL 0x5C, reticle_next_label, 2, 1   ; st_srp_reticle_next_action
    CONTROL 0x61, reticle_previous_label, 2, 1   ; st_srp_reticle_previous_action
    CONTROL 0x5D, reticle_size_label, 2, 1   ; st_srp_reticle_size_action
    CONTROL 0x5E, reticle_colour_label, 2, 1   ; st_srp_reticle_colour_action
    CONTROL 0x5F, reticle_brighter_label, 2, 1   ; st_srp_reticle_brighter_action
    CONTROL 0x60, reticle_dimmer_label, 2, 1   ; st_srp_reticle_dimmer_action
    CONTROL 0x2A, 0x9FCA88, 2, 1   ; st_dealy_breath_action
    CONTROL 0x27, 0x9FCAB8, 2, 1   ; st_weapon_reload_action
    CONTROL 0x62, pump_weapon_label, 2, 1   ; st_kb_pump_weapon (patch 420)
    CONTROL 0x09, 0x9FCBE4, 2, 1   ; st_next_fire_queue_action
    CONTROL 0x0A, 0x9FCBD0, 2, 1   ; st_next_ammo_action
    CONTROL 0x1D, 0x9FCB38, 2, 1   ; st_first_weapon_action
    CONTROL 0x1E, 0x9FCB20, 2, 1   ; st_second_weapon_action
    CONTROL 0x24, 0x9FCBC0, 2, 1   ; st_next_weapon
    CONTROL 0x25, 0x9FCBB0, 2, 1   ; st_prev_weapon

    ; melee, use
    CONTROL 0x21, 0x9FCAF8, 2, 1   ; st_melee_action
    CONTROL 0x35, 0x9FC9D0, 2, 1   ; st_use_action
    CONTROL 0x36, 0x9FC9C0, 2, 1   ; st_drop_action
    CONTROL HOLD_ARTIFACT, hold_artifact_label, 2, 1   ; st_hold_artifact_action (H): patch 78's carry chord

    ; the items' "next" keys together (the owner, 2026-11-23: "next medkit, next grenade, next art should
    ; be close by"): the next grenade, the next medkit, the next artefact
    CONTROL 0x20, 0x9FCB08, 2, 1   ; st_throw_grenade_action ("Next grenade")
    CONTROL 0x59, use_next_medkit_label, 2, 1   ; st_use_next_medkit_action
    CONTROL 0x58, use_next_artefact_label, 2, 1   ; st_use_next_artefact_action

    ; the quick slots
    CONTROL 0x39, 0x9FCA70, 2, 1   ; st_quick_use_action_1
    CONTROL 0x3A, 0x9FCA58, 2, 1   ; st_quick_use_action_2
    CONTROL 0x3B, 0x9FCA40, 2, 1   ; st_quick_use_action_3
    CONTROL 0x3C, 0x9FCA28, 2, 1   ; st_quick_use_action_4
    CONTROL 0x3D, 0x9FCA10, 2, 1   ; st_quick_use_action_5
    CONTROL 0x3E, 0x9FC9F8, 2, 1   ; st_quick_use_action_6

    ; patch 149's sixteen but the two "next" above (item_hotkeys_026g.asm's `actions`), no default
    ; key but the oxygen tank's (Z): artefacts, medicines, grenades, the others
    CONTROL 0x4A, use_onyx_label, 2, 1   ; st_use_onyx_action
    CONTROL 0x4B, use_spring_label, 2, 1   ; st_use_spring_action
    CONTROL 0x4C, use_lifebone_label, 2, 1   ; st_use_lifebone_action
    CONTROL 0x4D, use_bandages_label, 2, 1   ; st_use_bandages_action
    CONTROL 0x4E, use_medkit_label, 2, 1   ; st_use_medkit_action
    CONTROL 0x4F, use_military_medkit_label, 2, 1   ; st_use_military_medkit_action
    CONTROL 0x50, use_blackmarket_medkit_label, 2, 1   ; st_use_blackmarket_medkit_action
    CONTROL 0x51, use_science_medkit_label, 2, 1   ; st_use_science_medkit_action
    CONTROL 0x52, use_antitoxin_label, 2, 1   ; st_use_antitoxin_action
    CONTROL 0x53, use_painkiller_label, 2, 1   ; st_use_painkiller_action
    CONTROL 0x54, use_rgd5_label, 2, 1   ; st_use_rgd5_action
    CONTROL 0x55, use_rdgm_label, 2, 1   ; st_use_rdgm_action
    CONTROL 0x56, use_trap_label, 2, 1   ; st_use_trap_action
    CONTROL 0x57, use_oxygen_tank_label, 2, 1   ; st_use_oxygen_tank_action

    ; communication: the spot, the chat, then the three voice keys side by side by their reach (the owner,
    ; 2026-12-07: "make sure it is properly sorted in bindings ui"): the 10 m voice, the team radio, the radio to all
    CONTROL 0x22, 0x9FCAE8, 2, 1   ; st_spot_action
    CONTROL 0x3F, 0x9FC9E0, 2, 1   ; st_start_chat_action
    CONTROL PTT_NEARBY, ptt_nearby_label, 2, 1   ; st_ptt_nearby_action (O): patch 66's 10 m voice
    CONTROL 0x47, 0x9FC900, 2, 1   ; st_ptt_action ("Talk on team radio", P): the game's row is group 1 (chat), type 0
                                   ; (its key button disabled, BindKeyRender.as); patch 66's push-to-talk is a game
                                   ; key, rebindable
    CONTROL PTT_ALL, ptt_all_label, 2, 1   ; st_ptt_all_action (I): patch 66's radio to all
    CONTROL 0x63, call_companion_label, 2, 1   ; st_srp_call_companion_action (B): patch 611
    CONTROL 0x64, night_vision_label, 2, 1   ; st_srp_night_vision_action (L): patch 632, a mission's goggles

    ; the interface and screenshots
    CONTROL TOGGLE_UI, hide_interface_label, 2, 1   ; st_hide_interface_action (F9)
    CONTROL SCREENSHOT, screenshot_label, 2, 1   ; st_screenshot_action (F11): patch 152
    CONTROL SCREENSHOT_NO_UI, screenshot_no_ui_label, 2, 1   ; st_screenshot_no_ui_action (F12)

    ; the lobby's (group 0) and the chat's (group 1)
    CONTROL 0x40, 0x9FC9A4, 0, 1   ; st_show_character_action
    CONTROL 0x41, 0x9FC988, 0, 1   ; st_show_inventory_action
    CONTROL 0x42, 0x9FC974, 0, 1   ; st_show_shop_action
    CONTROL 0x43, 0x9FC95C, 0, 1   ; st_show_options_action
    CONTROL 0x44, 0x9FC944, 0, 1   ; st_show_friends_action
    CONTROL 0x45, 0x9FC92C, 1, 0   ; st_send_message_action
    CONTROL 0x46, 0x9FC910, 1, 0   ; st_select_send_to_action
controls_end:

ptt_nearby_action:                 ; in data: the action table (item_hotkeys_026g.asm) points at it
    db "ptt_nearby", 0
ptt_all_action:
    db "ptt_all", 0
hide_interface_action:
    db "hide_interface", 0
screenshot_action:
    db "screenshot", 0
screenshot_no_ui_action:
    db "screenshot_no_ui", 0
