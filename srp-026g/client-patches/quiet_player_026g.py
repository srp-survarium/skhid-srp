"""A player whom a whole tick of the built exe leaves as they are, for the Unicorn checks of what a patch adds to one. A
player's tick is Rust from one end to the other (patch 489), so there is no place within it to start at: a check runs it
whole, and what goes on with every player in it (their clips, stamina, wounds and effects) finds here that there is nothing
to do."""
import struct

#: base_player::tick: ECX the player; (to when); ret 4
TICK = 0x2DAA60
#: the game's own functions that every tick calls, and what they are here: the clips' next event is never, and nothing of
#: them changed; the inventory weighs what it did; the effects on the screen go on by themselves
ANSWERS = {0x392300: "83c8ffc3", 0x3917D0: "31c0c20400", 0x2FC6E0: "31c0c3", 0x2DD8A0: "c20800", 0x2DDA40: "c3"}
#: a player's own: the inventory, the wounds and the body in the physics world, each there unless the check has one
INVENTORY, WOUNDS, BODY = 0x10C, 0x2E0, 0x494
WOUNDS_SIZE, OWNER, CONTROLLER_SIZE, INVENTORY_SIZE = 0x600, 0x3B0, 0x210, 0x200
#: how much of the check's memory it takes
SIZE = 0x10 + WOUNDS_SIZE + CONTROLLER_SIZE + INVENTORY_SIZE
#: what is asked of what is held: it goes on (when), whether they sprint with it, whether they crouch
HELD = {0x28: "c20400", 0x50: "31c0c3", 0x54: "31c0c3"}


def quiet(emu, player, room):
    """`room`: SIZE bytes of the check's, which nothing else uses."""
    word = lambda at: struct.unpack("<I", emu.mem_read(at, 4))[0]
    for at, code in ANSWERS.items():
        emu.mem_write(at, bytes.fromhex(code))
    emu.mem_write(room, bytes(SIZE))
    holder, wounds = room, room + 0x10
    controller = wounds + WOUNDS_SIZE
    emu.mem_write(holder, struct.pack("<I", controller))
    emu.mem_write(wounds + OWNER, struct.pack("<I", player))
    for at, thing in ((INVENTORY, controller + CONTROLLER_SIZE), (WOUNDS, wounds), (BODY, holder)):
        if not word(player + at):
            emu.mem_write(player + at, struct.pack("<I", thing))


def held(emu, methods, code):
    """The methods of what is held that a tick calls, where the check has none; `code`: 0x30 bytes of its own."""
    for n, (slot, does) in enumerate(HELD.items()):
        if emu.mem_read(methods + slot, 4) == bytes(4):
            emu.mem_write(code + 0x10 * n, bytes.fromhex(does))
            emu.mem_write(methods + slot, struct.pack("<I", code + 0x10 * n))
