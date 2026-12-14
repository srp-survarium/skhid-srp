; Patch 395 (build 2777): a weapon's waiting sounds and effects keep their own times when one of
; them plays late (rust/patches/src/delayed_catch_up.toml; docs/notes/weapon-death.md, "Shots
; that trail or drop").
;
; delayed_callbacks_queue<64>::process (0x245860) plays a chain's head once it is due, then adds
; now less the head's due to the due of every item of the chain (0x245904..0x245918): a head played
; early pulls the ones behind it as early, one played late pushes them as late. The queue is drained
; only at a draw of the weapon or at its next add, one link a call, so with frames of 50 ms and more,
; or a frame held up, each late play delays the rest of the burst for good: the shots trail their
; bullets more and more, and past 4 waiting (2 for one's own gun) add drops the new ones.
;
; delayed_chain_shift (0x245904, after the head played): the shift is now - due when the head played
; on time or early, as before; when it played late the head alone is moved to now (as the original
; moves it: a played head with no follower stays as its key's record, which add spaces the next sound
; from) and the ones behind keep their times, so the next process plays the next one that is due.
bits 32
section .text

%define SHIFT_LOOP 0x245910     ; process: add [eax+28h],ecx over the chain from eax

global delayed_chain_shift
delayed_chain_shift:            ; ebx now, edi the head + 8 (its due at +20h), esi the head
    mov ecx, ebx
    sub ecx, [edi + 20h]
    test ecx, ecx
    jle .follow                 ; on time or early: the chain follows the head
    mov [edi + 20h], ebx        ; late: the head's due is when it played (its key's record, add's spacing test)
    xor ecx, ecx                ; and the ones behind it keep their times
.follow:
    mov eax, esi
    jmp SHIFT_LOOP
