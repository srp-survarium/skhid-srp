"""A player whom a whole tick of the built exe leaves as they are, for the Unicorn checks of what a patch adds to one. A
player's tick is Rust from one end to the other (patch 489), so there is no place within it to start at: a check runs it
whole, and what goes on with every player in it (their clips, stamina, wounds and effects) finds here that there is nothing
to do."""
import struct

#: base_player::tick: ECX the player; (to when); ret 4
TICK = 0x2DAA60
#: base_player::set_input: ECX the player; (when, a turn and the keys held); ret 8. And one that asks for something
INPUT, WALKS = 0x2D86E0, struct.pack("<2I", 0, 1)
#: the first of the game's own functions that an input calls, when none of our patches keeps it from the player: it asks what is
#: at hand, here an item of no class of its own (inventory_item), whether that is an artefact
INPUT_GOES_ON = 0x300040
#: the game's own functions that every tick calls, and what they are here: the clips' next event is never, and nothing of
#: them changed; which clips is chosen again (SELECTS); the clips have the body at no place, and put it at none; the
#: effects on the screen go on by themselves; a resource asked for (QUERY) never comes
SELECTS, TREE_PLACE, TREE_SET_PLACE, QUERY = 0x2D9690, 0x39F360, 0x39F690, 0xE5B60
ANSWERS = {0x392300: "83c8ffc3", 0x3917D0: "31c0c20400", SELECTS: "c20400", TREE_PLACE: "8b442408c20c00", TREE_SET_PLACE: "c20800",
           0x2DD8A0: "c20800", 0x2DDA40: "c3", QUERY: "c3"}
#: the import GetEnvironmentVariableA, which says that no switch of our patches is set
ENVIRONMENT, NOT_SET = 0x8701B4, "31c0c20c00"
#: a player's own: the inventory, what is in the hands, the wounds and the body in the physics world, each there unless the
#: check has one
INVENTORY, HANDS, WOUNDS, BODY = 0x10C, 0x128, 0x2E0, 0x494
#: their tree of clips, which an input that turns them asks for: `quiet` leaves it to checks whose player is that large
CLIPS = 0xE850
#: and whose skills the stamina asks: those of the kit; how much it can be, and how much of it there is
KIT, PROFILE, KITS_AT, KIT_SIZE = 0x115, 0x6B8, 0xF4, 0x704
STAMINA_MOST, STAMINA_KIT, STAMINA_LEFT, FULL = 0x6C0, 0x708, 0x72C, 0x42C80000
WOUNDS_SIZE, OWNER, CONTROLLER_SIZE, INVENTORY_SIZE = 0x600, 0x3B0, 0x210, 0x200
#: a player's method that has them die (when), which returns here: where it is in the check's memory
DIES, DIES_AT, DEATH = 0x4C, 0x18, "c20400"
#: what is in empty hands: a battery of the match's own class (victory_item_core), which no player of a game has, with its
#: methods replaced; and how much a table of methods and what they do take
THING_SIZE, METHODS_SIZE, CODE_SIZE, NOBODYS = 0x300, 0x60, 0x80, 0xA13DBC
#: what is at hand: the first pocket, its item, where that says how it is used, which entry of the dictionary it is, how many of
#: it there are, and in the entry whether it is a stack: nothing of an item is there, so it is its own
FIRST_POCKET, ITEM, KEPT, USED_AS, ENTRY, COUNT, STACKS, ITEM_SIZE = 0x140, 0xA1395C, 0xD0, 0x24C, 0x25C, 0x260, 0x22A, 0x270
#: how much of the check's memory it takes
SIZE = 0x20 + WOUNDS_SIZE + CONTROLLER_SIZE + INVENTORY_SIZE + THING_SIZE + METHODS_SIZE + CODE_SIZE + ITEM_SIZE
#: where the tick of what is held is in its methods
TICKS = 0x28


def tick_goes_on(emu, player):
    """The first of the game's own functions that a tick calls, when none of our patches keeps it from the player: the tick of what
    is in their hands."""
    held, = struct.unpack("<I", emu.mem_read(player + HANDS, 4))
    methods, = struct.unpack("<I", emu.mem_read(held, 4))
    return struct.unpack("<I", emu.mem_read(methods + TICKS, 4))[0]
#: what is asked of what is held: whether they may take it and keep it (who), to look up or down (how far), its tick (when) and what it does then, whether
#: it can be put away, whether they sprint with it, whether they crouch
HELD = {0: "b001c20400", 4: "b001c20400", 0xC: "c20400", 0x28: "c20400", 0x2C: "c3", 0x30: "31c0c3", 0x50: "31c0c3", 0x54: "31c0c3"}


def quiet(emu, player, room):
    """`room`: SIZE bytes of the check's, which nothing else uses."""
    word = lambda at: struct.unpack("<I", emu.mem_read(at, 4))[0]
    for at, code in ANSWERS.items():
        emu.mem_write(at, bytes.fromhex(code))
    emu.mem_write(room, bytes(SIZE))
    holder, not_set, wounds = room, room + 0x10, room + 0x20
    emu.mem_write(not_set, bytes.fromhex(NOT_SET))
    emu.mem_write(ENVIRONMENT, struct.pack("<I", not_set))
    controller = wounds + WOUNDS_SIZE
    emu.mem_write(holder, struct.pack("<I", controller))
    emu.mem_write(wounds + OWNER, struct.pack("<I", player))
    inventory = controller + CONTROLLER_SIZE
    thing = inventory + INVENTORY_SIZE
    methods = thing + THING_SIZE
    item = methods + METHODS_SIZE + CODE_SIZE
    for at, value in ((0, ITEM), (KEPT, 1000), (USED_AS, 1), (ENTRY, item), (COUNT, 1), (STACKS, 1)):
        emu.mem_write(item + at, struct.pack("<I", value))
    emu.mem_write(inventory + FIRST_POCKET, struct.pack("<I", item))
    emu.mem_write(thing, struct.pack("<I", NOBODYS))
    emu.mem_write(NOBODYS, bytes(METHODS_SIZE))
    held(emu, NOBODYS, methods + METHODS_SIZE)
    own = word(player) or methods
    emu.mem_write(room + DIES_AT, bytes.fromhex(DEATH))
    if not word(own + DIES):
        emu.mem_write(own + DIES, struct.pack("<I", room + DIES_AT))
    kit = word(player + PROFILE) + KITS_AT + KIT_SIZE * emu.mem_read(player + KIT, 1)[0]
    for at, its in ((0, own), (INVENTORY, inventory), (HANDS, thing), (WOUNDS, wounds), (BODY, holder), (STAMINA_KIT, kit),
                      (STAMINA_MOST, FULL), (STAMINA_LEFT, FULL)):
        if not word(player + at):
            emu.mem_write(player + at, struct.pack("<I", its))


def held(emu, methods, code):
    """The methods of what is held that a tick calls, where the check has none; `code`: CODE_SIZE bytes of its own."""
    for n, (slot, does) in enumerate(HELD.items()):
        if emu.mem_read(methods + slot, 4) == bytes(4):
            emu.mem_write(code + 0x10 * n, bytes.fromhex(does))
            emu.mem_write(methods + slot, struct.pack("<I", code + 0x10 * n))
