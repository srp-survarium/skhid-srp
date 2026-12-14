/* The Rattle (artefact_rattle, data type 8), exe patch 59: the
 * artefact_rattle_core 0.20e left as stubs, written for 0.26g build 2777.
 * docs/notes/rattle.md has the owner's rules and the proof of every address.
 *
 * The object is the game's artefact<artefact_rattle_core> (artefact_base and
 * the wrapper's drawable at +340h, 360h bytes, built by the game's own
 * constructor 0x25FA10), then the Rattle's fields (struct rattle). Its vtable
 * is Rattle's (0xA06124, RTTI locator 0xA4C044) with the active's slots of
 * its own, as Spring's (0xA05F44) has them: the duration from the config,
 * taken off at each tick, ended at 0, serialized in state 4, its seconds on
 * the hud. Every Rattle has this vtable (no object keeps 0xA06124), so it is
 * the Rattle's identity: the Rust patches ask for it (rattle_vtable_address)
 * to tell an artefact's kind (vostok::artefact::kind).
 *
 * Its effect is on sound, presentation only. Carried, its carrier's steps
 * are heard less far: each copy's data/passive/srp_quiet_steps_modifier,
 * kept here (passive_quiet), is added to his kit's quiet steps by exe patch
 * 259 (quiet_steps.rs). Active, every game computes from the carrier's
 * artefacts (lockstep state) how loud the sounds he makes are, and marks the
 * sound's proxy (rattle_026g.asm): the point proxy others hear, and the hud
 * proxy his own game plays in first person, with the same quiet.
 * The marks are the quiet q, u16 at proxy+3Ah (the second of the proxy's ext
 * parameters, which the constructors 0x5A6B0 and 0x5A840 zero and no code
 * reads): gain 1 - q/65535.
 *
 * A Rattle wears as every combat artefact does (artefacts.md, "Wear from
 * activation"; patch 109 counts its uses at artefact_base::action): what a
 * worn copy takes off a sound is its factor's share times the copy's share
 * of full power, which patch 109 answers (artefact_skills_on_rattle_power).
 *
 * The Coil (artefact_coil, data type 13; docs/notes/coil.md) is the same
 * object with a vtable of its own and the same slots (coil_vtable): its
 * active's time from the config, taken off at each tick, ended at 0,
 * serialized in state 4, its seconds on the hud. What its press does (the
 * artefacts it disables) is patch 109's (vostok::coil); the cook makes one for
 * type 13 through patch 59's Rust (coil_construct).
 *
 * Every address is a VA of the original exe (image base 0x10000; never
 * rebased). The game's functions are called through the engine-function
 * library (engine_026g.h); the arena's link (link_026g.py) places this code
 * in the block rattle.code (after rattle_026g.asm's entries) and its mutable
 * state (rt_g: the quiet of the steps being played) in rattle.state.
 */
typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;
typedef int i32;

#include "engine_026g.h"

#define AT(base, offset, type) (*(type *)((u8 *)(base) + (offset)))
#define THISCALL __attribute__((thiscall))
#define STDCALL __attribute__((stdcall))

/* ---- the game ---------------------------------------------------------- */

/* The game's functions this code calls are the engine library's (engine_026g.tsv):
 * the config's child and has (0xF6B10, 0xF6C00), artefact_base's serialize,
 * deserialize and hud info (0x313670, 0x313760, 0x313880), the modifiers'
 * getter (0x2D5AE0) and the u32 field writer (0x1F48A0). */
/* artefact_base (client_patch.md 3.51, 3.52) */
#define I_INVENTORY 0x250
#define A_STATE 0x280
/* the inventory and the player */
#define INV_OWNER 0x174            /* the holder's interface: vt+0Ch the player */
#define INV_SLOTS 0x10C            /* the slots, 4 bytes each */
#define FIRST_ARTEFACT_SLOT 13     /* the artefact slots 13..18 (patch 54) */
#define LAST_ARTEFACT_SLOT 18
#define P_INVENTORY 0x10C          /* base_player's (process_quick_slots 0x2D8D6E) */
#define P_KIT 0x115
#define P_PROFILE 0x6B8
#define M_DURATION 39              /* artefact_duration (Spring's enable_active 0x311923) */
/* the weapon's sounds (play_sound_callback 0x297E20's effect) */
#define E_WEAPON 0x30              /* the weapon core */
#define W_USER 0x8                 /* its user, the player (set_user 0x2E2990) */
/* a sound proxy: the quiet (rattle_026g.asm reads it on the sound thread) */
#define PROXY_QUIET 0x3A
/* Rattle's (artefact<artefact_rattle_core>, client_patch.md 3.52) */
#define RATTLE_SIZE 0x360          /* 0x25E7C9 */

enum {
    ST_ACTIVE = 4,
    QUIET_MAX = 0xFFFF,
};

/* The three fire handler states of a weapon core and where each holds its
 * weapon_sound_effect (initialize 0x251760, 0x2529D0, 0x2533C0). */
static const struct {
    u32 vtable, effect;
} FIRE_HANDLERS[] = {
    {0xA04EE4, 0x168},             /* weapon_core_fire_state */
    {0xA05150, 0x170},             /* double_barreled_weapon_core_fire_state */
    {0xA05248, 0x170},             /* pistol_weapon_core_fire_state */
};

/* ---- the object -------------------------------------------------------- */

struct rattle {
    u8 base[0x340];                /* artefact_base */
    u8 drawable[0x20];             /* +340h the wrapper's: Rattle's draw reads the artefact by these offsets */
    u32 duration_ms;               /* +360h data/active/duration x 1000 */
    u32 left_ms;                   /* +364h the active's time left (Spring's m_time_left_to_deactivate) */
    union {
        struct {                   /* a Rattle's (rt_vtable) */
            float passive_quiet;   /* +368h data/passive/srp_quiet_steps_modifier (patch 259 reads it) */
            float active_steps;    /* +36Ch data/active/steps_sound_volume_3rd_person */
            float active_shots;    /* +370h data/active/shots_sound_volume_3rd_person */
        };
        struct {                   /* a Coil's (coil_vtable) */
            float reach;           /* +368h data/active/radius: metres its press disables within */
            float passive_reach;   /* +36Ch data/passive/radius: metres its Interference weakens within */
            float interference;    /* +370h data/passive/interference: the share of power a copy at full power takes */
        };
    };
    u32 pad;
};
_Static_assert(__builtin_offsetof(struct rattle, duration_ms) == RATTLE_SIZE, "after Rattle's object");
_Static_assert(sizeof(struct rattle) == 0x378, "rattle");
_Static_assert(__builtin_offsetof(struct rattle, reach) == 0x368 && __builtin_offsetof(struct rattle, passive_reach) == 0x36C
               && __builtin_offsetof(struct rattle, interference) == 0x370, "fields_026g.tsv's skhid::rattle Coil fields");

/* the steps' quiet while on_player_sound_event or on_landing runs (the
 * point proxy's hook in 0x657C0 reads it; rattle_026g.asm) */
struct rt_globals {
    u32 pending;
};
struct rt_globals rt_g;
#define G (&rt_g)

/* ---- small things freestanding code needs ------------------------------ */

static void *memset(void *to, int value, unsigned long size) {
    u8 *at = to;
    while (size--) *at++ = (u8)value;
    return to;
}

typedef struct {
    u32 data, data_high, name, name_high, crc;
    u16 type, count;
} cfg;
_Static_assert(sizeof(cfg) == 24, "a config value is 24 bytes");
enum { CFG_FLOAT = 2 };

static const cfg *child(const cfg *table, const char *key) {
    return (const cfg *)engine_cfg_child((const struct engine_cfg *)table, key);
}

/* A number as the loaders read one: a float, or an int converted (0x309B9D). */
static float number(const cfg *value) {
    union { u32 bits; float value; } as = {value->data};
    return value->type == CFG_FLOAT ? as.value : (float)(i32)value->data;
}

static u32 vt(const void *object, u32 offset) { return AT(*(const u8 *const *)object, offset, u32); }

/* The holder (the inventory's holder interface, vt+0Ch), 0 out of an inventory. */
static u8 *holder(const struct rattle *r) {
    u8 *inventory = AT(r, I_INVENTORY, u8 *);
    u8 *owner = inventory ? AT(inventory, INV_OWNER, u8 *) : 0;
    return owner ? ((THISCALL u8 *(*)(void *))vt(owner, 0xC))(owner) : 0;
}

/* The holder's modifier `index` on b (0x2D5AE0, k 1), as Spring's active. */
static float modified(const u8 *player, u32 index, float b) {
    const u8 *mods = AT(player, P_PROFILE, u8 *) + 0x704 * AT(player, P_KIT, u8) + 0xF4;
    return engine_apply_modifier((const struct player_params_modifiers_container *)mods, index, b, 1.0f);
}

static const char RT_FILE[] = ".\\artefact_rattle_core.cpp";
static const char RT_SERIALIZE[] = "survarium::artefact_rattle_core::serialize";

static void field_u32(struct buffer_writer *writer, const u32 *value, u32 line, const char *name) {
    engine_write_u32(value, writer, RT_FILE, line, RT_SERIALIZE, name);
}

static u32 read32(u8 *reader) {
    u8 *at = AT(reader, 4, u8 *);
    AT(reader, 4, u8 *) = at + 4;
    return AT(at, 0, u32);
}

/* ---- the vtable's slots ------------------------------------------------ */

/* +78h tick_impl (dt, time), state 4: Spring's 0x311890. */
THISCALL void rt_tick_impl(struct rattle *r, u32 dt, u32 time) {
    (void)time;
    r->left_ms = r->left_ms > dt ? r->left_ms - dt : 0;
}

/* +80h enable_active (time): Spring's 0x3118D0, the duration as the holder's
 * artefact_duration modifier makes it. */
THISCALL void rt_enable_active(struct rattle *r, u32 time) {
    (void)time;
    u8 *player = holder(r);
    float duration = (float)r->duration_ms;
    if (player) duration = modified(player, M_DURATION, duration);
    r->left_ms = duration > 0 ? (u32)duration : 0;          /* floor: positive */
}

/* +88h disable_active: from the active's end and a death (Lifebone's 0x312450). */
THISCALL void rt_disable_active(struct rattle *r) { r->left_ms = 0; }

/* +8Ch active_effect_ended: Spring's 0x311990 (0.20e's and 0.26g's Rattle: true at once). */
THISCALL u32 rt_active_effect_ended(struct rattle *r) { return r->left_ms == 0; }

/* +48h the hud's info: artefact_base's, then the active's seconds (Spring's 0x311A60). */
THISCALL void rt_ui_info(struct rattle *r, u8 *out) {
    engine_artefact_ui_info(r, out);
    AT(out, 2, u16) = (u16)((r->left_ms + 999) / 1000);
}

/* +68h serialize: artefact_base's, then the time left in state 4 (Spring's 0x3119A0). */
THISCALL void rt_serialize(struct rattle *r, struct buffer_writer *writer, u32 dumper) {
    engine_artefact_serialize((struct artefact *)r, writer, dumper);
    if (AT(r, A_STATE, u32) == ST_ACTIVE) field_u32(writer, &r->left_ms, 0x41, "m_time_left_to_deactivate");
}

/* +6Ch deserialize: its mirror (Spring's 0x3119E0); 0 out of state 4. */
THISCALL void rt_deserialize(struct rattle *r, struct buffer_reader *reader, u32 a, u32 b) {
    engine_artefact_deserialize((struct artefact *)r, reader, a, b);
    r->left_ms = AT(r, A_STATE, u32) == ST_ACTIVE ? read32((u8 *)reader) : 0;
}

/* artefact<artefact_rattle_core>'s (0xA06124, its RTTI locator 0xA4C044
 * before it) with the Rattle's slots: the Rattle's and the Coil's. */
#define RATTLE_SLOTS \
    0x260860, 0xF1900, 0xF1F00, 0xF1F40, 0xFDA90, 0xFDA90, 0xFDA90, 0x1AF330, 0x2FFC40, 0x2FFC80, 0x243590, \
    0x313300, 0x313470, 0x313490, 0x313470, 0x1AF330, 0x2FFCE0, 0x2FFD50, \
    (u32)rt_ui_info,                               /* +48h (0x313880) */ \
    0x300040, 0x300040, 0x246380, 0x246380, 0x300040, 0x300040, 0x300040, \
    (u32)rt_serialize,                             /* +68h (0x313670) */ \
    (u32)rt_deserialize,                           /* +6Ch (0x313760) */ \
    0x25FB30, 0x313200, \
    (u32)rt_tick_impl,                             /* +78h (0x15A4B0 `ret 8`) */ \
    0x1AF330,                                      /* +7Ch passive on: nothing to link */ \
    (u32)rt_enable_active,                         /* +80h (0x75AF0 `ret 4`) */ \
    0x1AF330,                                      /* +84h passive off */ \
    (u32)rt_disable_active,                        /* +88h (0x1AF330 `ret`) */ \
    (u32)rt_active_effect_ended                    /* +8Ch (0x372420 `mov al,1 / ret`) */
__attribute__((used)) const u32 rt_vtable[1 + 36] = {0xA4C044, RATTLE_SLOTS};
__attribute__((used)) const u32 coil_vtable[1 + 36] = {0xA4C044, RATTLE_SLOTS};
_Static_assert(sizeof rt_vtable == 37 * 4 && sizeof coil_vtable == 37 * 4, "36 slots");

/* The vtable every Rattle has (rt_construct writes it): the Rattle's identity
 * (engine_026g.tsv's arena row, for vostok::artefact::kind). */
unsigned int rattle_vtable_address(void) { return (u32)(rt_vtable + 1); }

/* The vtable every Coil has (coil_construct writes it): the Coil's identity. */
unsigned int coil_vtable_address(void) { return (u32)(coil_vtable + 1); }

/* ---- the cook ---------------------------------------------------------- */

/* After Rattle's constructor (0x25E72C, the cook's case for type 8, which
 * only calls it with memory: 0x25E716): the vtable and the config's numbers,
 * every one in the Rattle's config (pack rattle). 0.26g's artefacts keep the
 * duration in data/active (0.20e's Rattle in data). */
STDCALL struct rattle *rt_construct(struct rattle *r, const cfg *root) {
    memset((u8 *)r + RATTLE_SIZE, 0, sizeof *r - RATTLE_SIZE);
    AT(r, 0, const u32 *) = rt_vtable + 1;
    const cfg *data = child(root, "data");
    const cfg *passive = child(data, "passive"), *active = child(data, "active");
    r->duration_ms = (u32)(number(child(active, "duration")) * 1000.0f + 0.5f);
    r->passive_quiet = number(child(passive, "srp_quiet_steps_modifier"));
    r->active_steps = number(child(active, "steps_sound_volume_3rd_person"));
    r->active_shots = number(child(active, "shots_sound_volume_3rd_person"));
    return r;
}

/* The cook's construct for type 13 (patch 59's Rust, vostok::coil): Rattle's
 * constructor, then the Coil's vtable and numbers, every one in its config
 * (pack coil): the active's duration and its reach, data/active/radius; its
 * Interference's reach and share, data/passive/radius and interference. */
void *coil_construct(void *effect, const struct engine_cfg *root, void *memory, void *scene) {
    struct rattle *r = engine_rattle_construct(effect, root, memory, scene);
    memset((u8 *)r + RATTLE_SIZE, 0, sizeof *r - RATTLE_SIZE);
    AT(r, 0, const u32 *) = coil_vtable + 1;
    const cfg *data = child((const cfg *)root, "data");
    const cfg *passive = child(data, "passive"), *active = child(data, "active");
    r->duration_ms = (u32)(number(child(active, "duration")) * 1000.0f + 0.5f);
    r->reach = number(child(active, "radius"));
    r->passive_reach = number(child(passive, "radius"));
    r->interference = number(child(passive, "interference"));
    return r;
}

/* ---- the quiet --------------------------------------------------------- */

static float clamp01(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }

/* Patch 109's entry (artefact_skills.toml, `artefact.rattle_power`; cdecl,
 * every register kept): the share of full power a carried Rattle in its
 * passive or active has by its wear, 1 a fresh one. */
void artefact_skills_on_rattle_power(const struct rattle *r, float *power);

/* A factor as a copy at `power` gives it: what a fresh one takes off, times
 * the power (as a worn Onyx's protect, OnyxProtection::at_power). */
static float worn(float factor, float power) {
    factor = clamp01(factor);
    return power == 1.0f ? factor : 1.0f - (1.0f - factor) * power;
}

/* The gains of what `player` makes, for others and himself alike: his steps
 * and movement noise, his shots, each x every active Rattle's factor as the
 * copy's wear leaves it (a carried one's steps are patch 259's: how far). */
static void gains(const u8 *player, float *steps, float *shots) {
    *steps = 1, *shots = 1;
    u8 *inventory = player ? AT(player, P_INVENTORY, u8 *) : 0;
    if (!inventory) return;
    for (u32 slot = FIRST_ARTEFACT_SLOT; slot <= LAST_ARTEFACT_SLOT; ++slot) {
        const struct rattle *r = AT(inventory, INV_SLOTS + 4 * slot, const struct rattle *);
        if (!r || AT(r, 0, const u32 *) != rt_vtable + 1 || AT(r, A_STATE, u32) != ST_ACTIVE) continue;
        float power;
        artefact_skills_on_rattle_power(r, &power);
        *steps *= worn(r->active_steps, power);
        *shots *= worn(r->active_shots, power);
    }
}

/* gain -> quiet: 0 the stock, 65535 silent */
static u32 quiet(float gain) {
    float q = (1.0f - clamp01(gain)) * (float)QUIET_MAX + 0.5f;
    return q >= (float)QUIET_MAX ? QUIET_MAX : (u32)q;
}

/* on_player_sound_event's and on_landing's hooks: the quiet of `player`'s
 * steps, for the point and hud proxies 0x657C0 makes until the hook clears it. */
STDCALL void rt_steps(const u8 *player) {
    float steps, shots;
    gains(player, &steps, &shots);
    G->pending = quiet(steps);
}

/* play_sound_callback's point proxy (0x297F79) and hud proxy (0x297F5E, the
 * user in first person): `effect` a weapon's weapon_sound_effect, `out` &the
 * proxy's pointer. A fire handler's effect gets its user's shot quiet. */
STDCALL void rt_shot(const u8 *effect, u8 *const *out) {
    u8 *proxy = out ? *out : 0;
    if (!proxy || !effect) return;
    int fire = 0;
    for (u32 i = 0; i < sizeof FIRE_HANDLERS / sizeof FIRE_HANDLERS[0]; ++i)
        fire |= AT(effect - FIRE_HANDLERS[i].effect, 0, u32) == FIRE_HANDLERS[i].vtable;
    if (!fire) return;
    const u8 *weapon = AT(effect, E_WEAPON, const u8 *);
    float steps, shots;
    gains(weapon ? AT(weapon, W_USER, const u8 *) : 0, &steps, &shots);
    u32 q = quiet(shots);
    if (q) AT(proxy, PROXY_QUIET, u16) = (u16)q;
}
