; Patch 358: a named config lookup starts its key's CRC at 0xFFFFFFFF without
; reversing it bit by bit (rust/patches/src/config_key_crc.toml's `code` hooks).
;
; binary_config_value::operator[] (0xF6B10) and value_exists (0xF6C00) each
; reverse the 32 bits of the constant 0xFFFFFFFF, one bit a turn with a branch
; (0xF6B2B..0xF6B51, 0xF6C1D..0xF6C3D), for every key a map's configs look up:
; about two million times each on a load of Rudnya or School. The reverse is
; 0xFFFFFFFF. EBX is the running CRC in both; the loops' EAX, ECX, EDX and
; (in value_exists) EBP are written again before they are read. The game then
; initializes its table (0x1C210), hashes the key and searches the children
; as before. check_config_key_crc_026g.py runs both functions in both exes.
BITS 32
section .text
global config_child_crc_seed, config_has_crc_seed

config_child_crc_seed:              ; the jump from 0xF6B2B
    mov ebx, -1
    jmp 0xf6b51                     ; call 0x1C210, then the key's hash

config_has_crc_seed:                ; the jump from 0xF6C20
    mov ebx, -1
    jmp 0xf6c3d
