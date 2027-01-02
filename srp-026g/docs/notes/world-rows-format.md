# A world as its rows: the next format (design, not built)

The owner, 2027-01-02: the world's byte format may change, to gain performance, and so that no field means many
things. This is the design of that change. Nothing of it is on the wire: until every part of a match's state is rows in
the game (`PLAN-RUST-ENGINE.md`, 2h), games write and read today's format, and no lane changes it piece by piece. The
change is one switch: the format, the number a game reports of a world, the check, the server's readers.

Numbers are instructions, counted over the 4,691 recorded worlds of 16 places and more (`match-state`'s corpus test with
`MATCH_STATE_COST=1`), a world's mean. "Today" is the format of revision 118. Numbers marked *est.* are worked out of
those counts and of sizes, not measured: nothing of the wire side is built.

## 1. What changes, in one paragraph

A world on the wire is its rows: each of the nine parts its tables, each table its length and its columns, each column
its live rows back to back, every value little-endian at a fixed width, every byte a value's. Writing a world is a copy
of the kept rows; reading one is the check and a copy. The number a game reports is the hash of exactly those bytes, so
a game takes it of its rows without writing anything, and the server takes it of an upload without reading it into
anything. The rows themselves are cleaned as they are laid out: one field, one meaning. Where a reader of the 2015 game
is still native, its shell writes the 2015 shape from the rows; the 2015 meaning lives there and nowhere else.

## 2. The bytes

```
world   = format: u16 (2)  places: u32  length of each part: 9 x u32  the nine parts, in the order of `Part`
part    = its tables and single rows, in the order its group names them
table   = length: u16, then each of its columns: `length` rows
row     = its fields in their order, each at its width, nothing between and nothing behind
```

- **A row has no spare bytes.** Today's rows have 29 `spare` fields (head 3, items 4, rest 4, trees 3, bullets 3,
  objects 5, effects 2, rules 4, statistics 1). A field that does not fill its row's alignment becomes a column of its
  own (a column of bytes beside a column of words), or the row's fields are widened to what they are (a `u8` killstreak
  that is the low byte of a `u16` becomes the `u16`). So a column in memory is its bytes on the wire.
- **A table of the places has the match's places, not 20.** The per-place tables (`fixed!` by `Place`) get their
  length from the setup: a keep, a hash and an upload take the roster's rows. Tables of place by place (who hurt whom)
  are the roster squared.
- **Numbers**: integers and floats by their bits. A time is `GameTime` (ms) or `Moment` (a time that has been; none of
  it is nought). An id is its index plus one in the narrowest width that holds its table's bound; none of an id is
  nought. These two are the only "none" that is a number, and no reader sees the number: the type's parse gives
  `Option`. Kept because it is the fast form: a column of `Option<id>` is one or two bytes a row and a block copy;
  a tag beside the id doubles the column and is fed and checked value by value.
- **A yes or no** is one byte, 0 or 1.
- **A closed set** is one byte, its member's number; the set is the domain.
- **A state whose variants carry data** lies in one of three ways, chosen by how many rows it has and who reads it.
  Each converts to the enum and back without loss (generated, with a generated test over every variant and over every
  byte string the check takes):
  1. *A present row.* "In use or not", "thrown or not", "carried or not" is a row in a table sorted by its owner, or no
     row. Most of today's presence flags are already this in `match-state` (a medkit's course, a grenade's flight, a
     battery's carrier). Memory and wire: the table.
  2. *A tag column beside value columns.* The tag is a closed set in a column of bytes; each value a variant carries is
     a dense column; a row whose variant lacks a value has nought there, and the check holds it to nought. A pass reads
     a value column straight through and masks by the tag. For states a pass walks every tick (a gun's logic, a
     transition, a lexeme's events).
  3. *A packed row.* The tag and the widest variant's bytes in one row, unused bytes nought; the column's accessor
     gives and takes the enum. For states read one at a time (a rule's phase, an artefact's state).
  In all three the writer writes nought where a variant has nothing and the check refuses anything else: one world has
  one byte string, and the hash of the bytes is the hash of the world.
- **What a pass works out is not on the wire**: a bullet's place and speed, its config and its round's drag, a
  player's eye, a tree's running sums. Columns marked `derived` (built: `match_state::told`).
- **A float a world normalises is normalised where it is stored.** Today's writer turns -0.0 and denormals of a tree
  into 0, so a game that loaded a world computes with other bits than the game that wrote it. With the hash over the
  rows that would be a difference; so the row's setter does it, for every game alike. It changes what a match computes
  in the last bit: at the switch, with the `next` row, not before.

The hash: XXH32 over each part's bytes, then over the places and the nine numbers (built, over the rows, for the game:
`World::number`). The server hashes the upload's nine stretches.

## 3. The check

One definition, in `match-state`, with `srp-validate`'s domain types: the parse of a world's bytes into rows. The
server runs it on every upload, the game on every world before it loads it (patch 87), the tools on recordings. There
is no second reader: the server's own decoder of standings and rules (`match_msgs/snapshot.rs`, some 2,000 lines) reads
rows.

A byte becomes a typed value only through its type's parse, so the check runs over the bytes before the copy (a byte
that is no member of its set is never an enum in memory). Five layers, each total over its input:

1. **The frame.** The format's number; the nine lengths sum to the body; every table's length is within its bound;
   every column is `length` rows; a part ends exactly where its last column ends. Today's format has no lengths for
   most things and is held together by a wrong field throwing the reader off; here every such protection is one of
   these explicit rules.
2. **The columns**, by the field's type, generated by `row!` from the fields (the domain is the type's; a field
   narrower than its type gets the newtype that says so):

   | type of field | its check | cost a value |
   |---|---|---|
   | `u8` `u16` `u32`, `GameTime`, a seed | none: every value is one | 0 |
   | yes or no | below 2 | 1 compare |
   | closed set | below its count | 1 compare |
   | id, `Option<id>` | 1..=bound, 0..=bound | 1 compare |
   | `Moment`, `Option<Moment>` | not nought, any | 0 or 1 |
   | finite float, unit float (0..=1), bounded float | not NaN or infinite; within its bounds | 1 to 2, four at a time with SSE2 |
   | set of places | no bit past the match's places | 1 |
   | short list in a row | length within its room, the rest nought | 1 + its values |
   | tag with value columns | tag in its set; each value column's row in its variant's domain, nought where the variant has none | 1 + its values |

3. **The tables.** A sorted table's keys rise (strictly where an owner has one row); an owner's rows are one stretch;
   an index into another table is below that table's length.
4. **The setup.** Counts that are the match's (the roster, a kit's items, a body's parts, a map's batteries, zones and
   artefacts, the registered clips), and every index into the setup's lists. The setup is rows too
   (`match_state::setup`), the same on the server and in the game.
5. **Between parts.** One place uses one object; a carried battery is in one place's hands; a mode's standing is its
   rule's.

What it costs: a full server's world has about 17 thousand values in 55 KB (below); some 10 thousand need a compare,
floats four at a time: 40 to 60 thousand instructions for layers 1 to 3, and the setup's and the relations' rules over
20 places, 400 slots and the objects some 20 to 60 thousand more: *est.* 60 to 120 thousand a world. Today, counted: the check of
the bytes 1,390,555, the read into rows 2,978,103.

### Rules that go, and what takes their place

A rule of the form "one of these values unless that other field says otherwise" becomes one tag's closed set. Gone with
the format, by part (today's rule, then what holds instead):

- *Frame*: the animated byte and the tree's bit length; "the structure ends exactly at `T`"; the native reader's
  memory budget; pad bits. Instead: lengths.
- *Head*: the artefact slots' begin only if their count is not 0; the battery's animation byte only outside a carry;
  emitter bytes only if it exists; the pickup record's zero rules (a pending gun, a magazine, a wear only with a pick).
  Instead: `Option`s and variants.
- *Items*: no kit or slot bytes after an owner of none; medkit fields only if active; spin and heat 0 unless the gun
  spins; an ammo switch only for a list of two, its next id only with a time; a shot's bytes only with a time; breath
  only if aimed; a state's bytes by its class; the waited handle within the set its state allows. Instead: an item is
  one enum by class, a gun's state one enum, a transition `Settled` or `Moving`.
- *Rest*: usable data only with its flag; the controller exactly when alive; the turn record by a tag byte and its
  footer equal to its header; the second sights "unless 0 or 5 bytes are left" and the spring "exactly when 5 bytes are
  left"; "nothing left over". Instead: presence is a row or a variant, never what is left of the bytes.
- *Trees*: a fade's pick below the tree's fade count; events and a second interval by their bits; the times' and
  floats' tables (least, width, picks below the unique count, no more taken than held). Instead: values in place.
- *Bullets*: the ignorable object is the shooter; lamp bits past the count are 0; one burning record a mask bit.
- *Objects*: a grenade's parts by its bits; a trap's fields unless removed; the next spawn time only with its flag; kit
  and slot only with an owner; the extended wear only when it does not fit inline; which states have an owner.
- *Effects*: the twelve constants and two equalities of the one effect a world may have (its row keeps the seven
  numbers that vary).
- *Rules*: the start time exactly when the state is not 0; the container byte deciding a battery's record; inside
  counts equal to their masks; every `m_size`.
- *Statistics*: a kit's event mask holding earlier kits' bits; an event's width by its number; a last taker by bit 7;
  each block only after the one before.

What stays, as it is: every bound against the match (layer 4), every relation (layer 5), every numeric domain (a
burn's 1 to 6,000 ms, a radius in decimetres, coordinates within the map).

## 4. One field, one meaning: what is unclean today

From reading the two defining crates (`srp-validate::world`, `world-frame`) against `match-state`'s rows, part by part.
"Rows" is what `match-state` holds today; much is already clean there, because the rows were made as types. The third
column is the row after the switch; where a native reader still wants the old shape, the part's shell writes it.

### The frame

| today | becomes |
|---|---|
| no version, no total length, six `u16` lengths, players' states by a mask with no lengths for their trees | section 2's head |
| physics section: always empty | gone |
| the time outside the body, again in the bullets', the rules' and the effects' heads | the world's one time |

### Head (6 rows, 34 fields)

| today | rows | becomes |
|---|---|---|
| a stored item's `u32`: a stack's amount or a condition, by the profile's item | raw `left: u32` | `Amount` or `Condition`, a tag column beside the number |
| current and target active object: `FF` none; a range of ids says own gun, picked gun or battery | `Option<ActiveIx>`, meaning still by range | `Nothing`, `Gun(slot)`, `Picked`, `Battery(ix)`; packed |
| active slot, grenade slot: 23 none; the grenade slot a grenade set's or the Sponge's artefact slot | `Option<Slot>` | `Option<WeaponSlot>`; `GrenadeSet(slot)` or `Sponge(slot)` |
| alive, has to die, select animations: three bytes; alive also decides whether a controller follows | three bools | one life state where they are one (to be read in the exe first) |
| stamina's four times, `FFFFFFFF` never | `GameTime` with the sentinel | `Option<Moment>` |
| carried weight and its "recalculate" flag; the two speed modifiers | kept | derived: not on the wire, if the exe's reader shows them to follow from the items |
| spotted mask of a carried battery | raw `u32` | a set of the two teams |
| the battery's user byte, effect counts (always 0), hit effects, pickup version | not kept | gone |
| the pickup record: 29 bytes packing drop, picks, pending, reload | its crate's enums | its fields as columns; its bytes only in the shell |
| actions: one bit an action | raw `u32` | an action set (a set is one meaning a bit; stays a word) |

### Items and what is held (13 rows, 55 fields)

| today | rows | becomes |
|---|---|---|
| which slots hold an item, and of what class: not in the bytes, found by walking the kit | `left: Option<Left>` and `class` apart | one `Option<Item>` by class: tag column, value columns |
| an item's owner place, kit, slot | kit kept twice | gone: the table's key |
| a gun's state: an index into the kit gun's state list, its class deciding the bytes | raw `state` beside `logic`, which can disagree | one enum of named states |
| the waited animation's byte: `FF` none, 0/2/4/6 packing whose view and which clip, 8 or 9 in a fire | `Option<u8>` | `View` and which, in the variants that wait |
| a transition's start time `FFFFFFFF` = settled, its floats written anyway | `started: Option` beside three floats | `Settled(value)` or `Moving{from, to, since, time}`: tag and four columns |
| mechanism: three bytes, spin and heat 0 unless the gun spins | spin and heat for all | by the mechanism's kind |
| a tank's `active` and `used_ms` | two fields | `Off` or `On{used}` |
| current ammo id: any byte when the gun's list is empty | raw `u8` | `Option<AmmoIx>` |
| a throw's grenade slot (23 none) and index (`FF` none) | two `Option`s | one `Option{slot, index}` |
| a hit part's last hit, 0 until the first | `GameTime(0)` | `Option<Moment>` |
| the portable object: one layout, in the held gun or in the carried battery | two columns | one row a place |
| the hands' part: present only for the gun in hands | columns that mean nothing without `held` | a row of the in-hands table, or none |

### Rest (15 rows, 49 fields)

| today | rows | becomes |
|---|---|---|
| the controller's 67 bytes: present when alive, unmarked | `controlled` and seven flags, position, motion, contact, all zero without it | a row of the controllers' table, or none |
| jump type 0 = none, beside `jumping` and the selector's jump | three places | one jump state |
| invulnerability time `FFFFFFFF` none, its fade always written | `Option` and a separate fade | `Option{until, fade}` |
| a body part's last hit 0 = never | `GameTime(0)` | `Option<Moment>` |
| the turn record: present by a tag byte; the tag says feet; a footer repeats the header | `Option<TurnHead>`, and samples sayable without one | one shape: head with its samples, or none |
| the carry: a tag 0..8 deciding which bytes mean something; a generation kept twice | its crate's enum | columns of the enum; the generation once |
| the second sights: present by the bytes left; two machines' bits in one byte | `Option<Record>` | always there; the sight's state and the reload apart |
| the shared spring: present when exactly 5 bytes are left | `Option`, a bare `f32` | `Option` of a float never below nought |
| stagger speed modifier, a part's speed modifier | kept | derived, if they follow from the recent hits |

### Trees (5 rows, 35 fields; 72 bytes a lexeme, 16 an operand)

Today: a bit stream. A lexeme is 51 to 79 bits and five or six floats, each float 32 bits or a pick of 1 to 10 bits
into a table of unique ones, each time 1 to 31 bits or a pick: 46 thousand instructions a tree to write, 35 thousand to
read (740,497 and 569,466 for a world's trees).

| today | rows | becomes |
|---|---|---|
| the tree's bit length, lexeme count, set of fades used, both tables | count and fades still in `Head` | gone: the tables' lengths |
| what a clip's event is: 6 bits, 0 none | `Option<ClipDue>` with raw bits | a present row in the events' table, `what` a closed set |
| a mark of four bits, all set none, belonging to the lists in `lists` | `Option<Few>` | the mark with its list |
| time driver, weight driver: 0 none | `u8`, 0 none | `Option` of the driver |
| group, weight group, unique id: all bits set none | `Option<Few>`, one type for three id spaces | three id types |
| the operand count of two bits (top level only) | two fields of two meanings | the records' count, once |
| `moved`: the first bone's place, or how far it moved its object | raw `[f32; 3]` | two variants by `moves_object` |
| times | bare `u32` | `GameTime` |

As rows a lexeme is some 60 bytes after the cleaning (no spare, no running sums, events only where one is due), so a
world's trees are about 11 KB against 3.5 KB of bits: the price of reading them with a copy.

### Bullets (11 rows, 49 fields)

| today | rows | becomes |
|---|---|---|
| a start velocity of all zero = the bullet is over | kept | a bullet that is over has no row; if the exe needs it one more tick, a yes-or-no |
| ammunition rank into the list of the gun in the shooter's slot; rank = length means none | raw `u8` beside `config`, which is `None` for a bullet read of bytes | `RoundIx` and `GunIx` of the setup: on the wire, so no bullet is ever unbound |
| material 0 = none or id 0 | raw `u8` | `Option<Material>` |
| stance `s8`, ricochets, trajectory changes (the low byte of a word) | raw | a stance's closed set, bounded counts |
| lamps by a magic, fixture and prop counts that are the map's | `fixtures`, `words` kept | bit sets of the setup's length |
| a pool's byte packing owner, slot, flammable; the gun by its owner's slot | three fields, `WeaponSlot` | `GunIx` |
| burning times in ms left, a pool's as a moment | the same split | one convention: moments |
| the fire's magic, version, counts, reserved bytes | gone | gone |

With the round and the gun on the wire the bullets' one load-time pass (binding each bullet to its config) goes away.

### Objects (15 rows, 46 fields)

| today | rows | becomes |
|---|---|---|
| no count, id, kind or length: the layout is the setup's list | `HeldList.what` kept for the bytes alone | gone: typed tables |
| a grenade's id (never read), a trap's deploy time (no reader), an artefact's container byte (any byte, only stored) | kept | gone |
| a trap's state timer, a zone group's next recharge, an anomaly state's finish time: compared with 0 by their readers | raw | `Option` where the exe's reader shows 0 to be none |
| an artefact's amount: a count, always 1 for an endless one, any value for one of no uses | `u16` | `Uses(n)` or `Endless` |
| an artefact's owner slot: 13 to 18 | any `Slot` | `ArtefactSlot` |
| an artefact's state against its kind and its owner (which states a Sponge may have, which have an owner) | representable, refused at the write | the variants carry the owner; a Sponge's states are the Sponge's table |
| group kind and zone count, an artefact's kind: the map's | kept | the setup's |
| 4x4 transforms of grenades, traps, a burst's cloud | `[f32; 16]` | position and rotation where the fourth column is shown constant; a cloud its centre |

### Effects (3 rows, 22 fields)

A world has no effect or one, and of that one only seven numbers vary. The row keeps those seven; the closing eight
constant bytes, the three constant closed sets, the ids that repeat the opening id and the child's constants are the
shell's to write.

### Rules (8 rows, 33 fields, and the rule crates' own states)

| today | rows | becomes |
|---|---|---|
| which mode's rule follows, and where it starts: not in the bytes | `Mode`, and again which one-row table is filled | `Mode` alone |
| the rule's own time, its entered mask beside three other such masks | kept | the world's time; one set of who entered |
| match started, its start time, the next spawn time | three fields | `Waiting` or `Playing{since, next_spawn}` |
| a point's two inside counts, by position | `[u8; 2]` | `allies`, `enemies`, or derived (they are recounted from the sensors) |
| team points, research scores, kills and deaths, team respawn flags, tickets: copies of what the statistics or another rule has | kept twice | once |
| spawn times and their variation: the mode's config | kept | the setup's |
| marks, spawn history, Freeze Tag's, the Hunt's and the Catch's per-place arrays, 80 bytes each for 20 places | fixed for 20 | the match's places |
| the range desk: 926 bytes, 32 builds and 20 x 18 incoming, `FF` none | one cell of 1,060 bytes | tables of what is there |
| an activation state 1..5 | raw `u32` | its closed set |

### Statistics (11 rows, 36 fields; 34,658 bytes at the bounds)

| today | rows | becomes |
|---|---|---|
| events: 28 counters a kit, one or two bytes by number, wrapping; numbers 6, 10, 14, 17, 18 mean other things by mode | `[[u16; 28]; 3]` | named counters, by mode where they differ |
| last killed enemy 0 = never; progress 0 = not carried, else steps + 1 | sentinels kept | `Option` |
| killstreak: the low byte of a `u16` | `u8` | `u16` |
| 20 records always, 20 x 20 damage and hit tables | fixed for 20 | the roster, and the roster squared |
| team points (five meanings by mode), team victory items, the winner: all follow from the rule | kept | gone: the rule has them |
| `m_active_in_match_players_mask`: Team Deathmatch's copy of its rule's mask, set by nobody elsewhere | kept | gone |
| a battery's first finder, left over from the match before and mended by the server in the first world | `Option<Place>` | none at a match's start, in the rows: the server edits no world |
| a departed place's pickup record of 29 bytes, of which only the drop can be set | the whole record | the drop |
| block versions and lengths, presence by the bytes left | `Keeps` | gone |
| weapon sums and death sums that equal event counters | kept in both | once |

### What the lanes that ported the parts found (2027-01-02)

Each lane read its part's objects while it made them Rust; what it found wasteful or undefined in today's format, and
which columns would take away the cost it cannot take away on the game's objects:

- *The world's save and load*: every part has a `u16` length; the physics part is always empty, and its length is
  written and hashed; a player's part ends in optional records told apart only by how many bytes remain; a state keeps
  a deep copy of each tree (7000h bytes a place) and the wire packs it again; twenty statistics records always, 40
  bytes each when empty, with no place id in a record. All gone with section 2's head, lengths and tables. The hash
  leaves out the world's time, a state's `is_over` and `resolves` and both of this game's own parts: the time is said
  beside the number, as today; `is_over` and `resolves` are to be read, and each is a row (and hashed) if a world of
  another game must have it, and no row if it is this game's keeping. The hash a state caches is cleared only when the
  state is made: right today only because the game hashes the state of its event horizon and the oldest. With a
  number a part, a part's number is kept beside the kept part and made again when the part was written: the "did not
  change" mark the columns already have. Counted there (a stand-in match of 16 places): with statistics a save is
  81,831 instructions and 22,628 words written, a load 44,348 and 12,260; without, 3,481 and 4,152.
- *Zones and batteries*: "player p is in zone z" is stored four times (the zone's inside list and heard list, the
  player's hearers list and count), kept in step by hand: one set of places a zone gives all four. A zone's row a
  tick: sensor on, the inside set, always or by interval, last hit, hitting, group; what a hit reads is fixed for the
  zone's life (damage, pierce, kind, parts, two curves): the setup's; its twenty effect references and clocks (560 of
  its 408h bytes) are cold, touched on enter, leave and save. What a zone's hit reads of a player (feet and speed,
  alive, place, team, protection's end and fade) lies on six cache lines today: one row by place. A battery: its state
  a closed set, clip over, carrier, container, shown to, and one set of hold matrices, where each of its eight state
  objects carries its own C8h bytes of them today. Users are saved as a count and places where a set of places says
  it; matrices with a constant fourth column.
- *A player's tick and step*: read together each tick, by place: the drug in use, the held gun, an artefact's carry,
  the gun's statistics row, the weight, the clips. The rows have the first three and the weight by place and the clips
  as tables; the statistics row of the held gun is to be a derived column by place. The inputs, a time-ordered table by
  place with the step's index kept, are no part of a world: a table of the host beside it.

### Where the clean form would cost speed

- `Option<id>` and `Option<Moment>` as a tag and a value: twice the column, fed value by value. Kept as one number
  with its none (section 2).
- Dense place-by-place tables (damage, hit times, carried distances) hold "nothing" as nought in most cells. A sparse
  list would say only what is; the dense one is read and summed without a branch and copied as a block. Kept dense,
  with nought meaning a count of nought, which is its one meaning.
- A state with many rows as a Rust enum in one column is fed and checked value by value. Forms 1 and 2 of section 2
  are for those; which columns, the next cost run says (the hash over today's rows, part by part).

## 5. What it buys

A world of 16 places and more, today against the rows (*est.* where marked):

| | today | as rows |
|---|---|---|
| a game's hash a tick | 1,542,595 (the bytes written, then their CRC) | over today's rows, counted: 733,681, most of it states and options fed value by value (trees 299,459, items 122,377, objects 116,368, rest 85,909); with rows that are their bytes, the hash of 50 KB a word at a time: *est.* 60 to 80 thousand |
| a game writes an upload | 1,472,314 | a copy of 50 KB and its packing: the copy *est.* under 10 thousand; the packing is not counted yet |
| the server takes an upload | the check 1,390,555, and for the rows' number the read 2,978,103 | unpacking, the check (*est.* 60 to 120 thousand) and the same hash |
| a joining or resynced game reads a world | 2,978,103 into rows (the native load: about 1.8 million) | unpacking, the same check and a copy |
| the trees of a world | 740,497 written, 569,466 read | their share of the copy and the check of 11 KB |
| a load's binding of bullets, the server's mending of the first world, a second decoder | there | gone |

### The size, and the bound

Measured over the 4,691 recorded worlds of 16 places (the corpus has none of more), as today's rows fed to a copy (not
yet cleaned: a state as a tag and its values, every per-place table whole):

| a world of 16 places | the median | the largest |
|---|---|---|
| today's bytes | 25,426 | 30,768 |
| today's bytes, packed | 10,751 | 16,048 |
| its rows | 49,624 | 59,736 |
| its rows, packed | 11,833 | 17,837 |

So the rows are twice today's bytes, and packed they are less than half of what travels today (today's upload is not
packed): 25 chunks of 480 bytes for the median world and 38 for the largest, against 53 and 65. The cleaning moves the
rows' size both ways (roster tables and copies gone; tags as columns): to be weighed again then. At 20 places a world
is a quarter more in its per-place parts, *est.* 62 KB and 15 KB packed.

Decided (2027-01-02): the rows keep their full width and the wire is the rows; nothing is narrowed to fit an old
bound. The bound of a world is what its tables' bounds sum to for the match's places, which the frame's check holds.
Today's bounds are the old format's and go with it: the body's 0xF000 (61,440) is the stack buffer the native hash
writes the world into; the upload's chunk header has a `u16` offset and total (65,535), 128 chunks of 480 bytes; the
download holds 126,734 bytes, packed only up to the game's 0xF000 unpack buffer.

**What travels is packed.** Most of a world is noughts and values that change slowly, so a world is packed for the
upload, for the download and at rest in a recording, and unpacked before anything else:

- The packing is an LZ4 block: byte-wise, no entropy coding, a decoder of some forty lines that allocates nothing and
  writes into a buffer of the world's bound. Written here, in Rust, for the game and the server alike. (Today a
  download is packed with LZMA2 and unpacked by the game's native code into its 0xF000 buffer.)
- Unpacking is total: a block that is none, or that would unpack past the bound, is refused before the check sees a
  byte. Then the check, then the copy. The hash is of the unpacked bytes, so packing touches neither the hash nor the
  check.
- The upload's chunks carry the packed bytes, under a header that numbers the chunks (the net lane's part of the
  switch, with the unpacking in Rust on both sides).
- A recording keeps uploads packed; the tools read both.
- What a world weighs packed is measured by the corpus test over the recorded worlds as today's rows (`weighed`, with
  `MATCH_STATE_COST=1`; the table above). Its packer is a plain greedy one with a table of 16,384 places; what packing
  and unpacking cost in instructions is not counted yet.

## 6. What it costs, and how it is staged

Until the switch: rows inside, today's bytes outside, written and read by `match-state`'s `encode` and `decode`, held
to revision 118's recorded worlds byte for byte by the corpus test. Each part's rows are cleaned when the part becomes
the game's own rows (the players first), and each cleaning keeps `encode` and `decode` exact, so cleaning is proven
against 118 part by part, before any byte on the wire changes.

The switch, one change:

- **The game**: writes and reads the rows' format (upload, a replay's key frames, a world from another game); reports
  the rows' number; patch 87 is `match-state`'s check.
- **The server**: the upload's check and its number; standings, results and caps read rows, not a second decoder
  (`match_msgs/snapshot.rs`); the bots read rows instead of the kept typed views (`bots/view*`, `driven.rs`: the bot
  gate of `AGENTS.md` applies); late join and resync pass the bytes on as today; the desync capture and `world_diff`
  compare columns by name; the scripted clients write rows; `sur_convert` and the replays' key frames; the upload's
  chunk header. Some 80 files read a world's bytes today.
- **Recordings and replays**: recorded before the switch are of the old format. Replays are refused by the `next` row
  of `simulation_changes.tsv`, as after any change of what a match computes. Recordings grow with the worlds (some two
  and a half times an upload): the server's disk and the corpus.
- **The corpus** stays the new parser's test: every recorded world is read by the old reader into rows, written in the
  new format, checked and read back, and must be the same rows with the same number; a bit turned in the new bytes is
  refused or is another world with another number (today's guard, made total: every byte string the check takes is the
  one its rows write).
- **The comparison with revision 118** stays what it is: the old writer remains in `match-state` as a debug dump
  (`SKHID_WORLD_DUMP`, and the old CRC beside the new number under `-dump_hashes`), so "this exe's world is 118's byte
  for byte" can be asked of any exe after the switch. Fields the new rows no longer have are written as what 118
  writes where that is defined (a count again from its rule) and as nought where 118 writes what nobody set.
- **Worlds of a game that writes the new format** before the merge: the headless local match records them into the
  corpus, and both checks (the server's and the game's) run over them.
- The old format's definition (`srp-validate::world`, `world-frame`) stays for the tools that read old recordings, and
  leaves the game and the server.

## 7. Decided, and open

- The size: full-width rows, packed for transport and at rest (above).
- Values that follow from others (carried weight and its flag, the two speed modifiers, a respawn point's inside
  counts, the stagger) leave the rows only after their readers in the exe are read, one by one. Until then each stays a
  row, and the check holds it to what it follows from where that is cheap.
- Open: what packing and unpacking cost, counted; the sizes again after the cleaning, and at 20 places.

### Which values follow from others: read, value by value

Read in the Rust that owns each (2027-01-02), its writers, its readers and its load; the owning lane confirms each at
the join. "Leaves" means it is no row and a load makes it; "stays" means a load needs the stored value.

| value | verdict | why |
|---|---|---|
| a body part's speed modifier | leaves | set in the same call as the part's health, from health, the part's most and the config's thresholds; a load sets it straight, without the "choose the clips again" its setter raises |
| stamina's spending and movement modifiers | leave | a function of the stored carried weight, the settings and the kit, made right after each sum of the weight; a load makes them after the items are loaded, from the stored weight, not from a weight summed anew |
| a respawn point's two inside counts | leave, once no native reader of them is left | each selection counts anew by the sensors and overwrites them before it decides; nothing in Rust decides by the stored ones |
| carried weight | stays | it lags what it is summed of: a shot takes a round without asking for a new sum, and a save can come between an event and the next sum |
| the weight's "sum again" flag | stays | it says an event came since the last sum; set at every load it would drop that lag and choose the clips again |
| low stamina | stays | it has two thresholds: between them either value is the state |
| the stagger's speed modifier | stays | it is made in the player's tick from the recent hits; a hit later in the same step is saved with the old modifier, and only a change of it chooses the clips again |

