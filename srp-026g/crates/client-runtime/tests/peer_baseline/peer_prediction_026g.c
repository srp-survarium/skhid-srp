#include "peer_prediction_026g.h"

_Static_assert(sizeof(pp_u32) == 4 && sizeof(pp_u64) == 8, "wire integer widths");

enum { AGE_MS = 150, FUTURE_MS = 100, RATE = 40, BURST = 8000 };
/* Known actions minus previous-weapon (bit 26): native 2D8D1Ch uses an
 * unmatched held-item marker FFh to select slot 47 in a 23-slot inventory.
 * Reject the whole hint, including authenticated hints; never rewrite it.
 * See match.md section 20 and the native contract check. */
#define ACTIONS 0x9bfff3ffu

static pp_u32 read32(const pp_u8 *p) {
    return (pp_u32)p[0] | (pp_u32)p[1] << 8 | (pp_u32)p[2] << 16 | (pp_u32)p[3] << 24;
}
static void write32(pp_u8 *p, pp_u32 n) {
    for (pp_u32 i = 0; i < 4; ++i) p[i] = (pp_u8)(n >> (8 * i));
}
static pp_u64 read64(const pp_u8 *p) { return read32(p) | (pp_u64)read32(p + 4) << 32; }
static void write64(pp_u8 *p, pp_u64 n) { write32(p, (pp_u32)n); write32(p + 4, (pp_u32)(n >> 32)); }
static void copy(pp_u8 *to, const pp_u8 *from, pp_u32 count) {
    for (pp_u32 i = 0; i < count; ++i) to[i] = from[i];
}
static int equal(const pp_u8 *a, const pp_u8 *b, pp_u32 count) {
    pp_u32 difference = 0;
    for (pp_u32 i = 0; i < count; ++i) difference |= a[i] ^ b[i];
    return difference == 0;
}
/* All live times are within a few seconds. The exact half range has no
 * ordering. Unsigned subtraction also handles the game clock wrapping. */
static int after(struct pp_time a, struct pp_time b) {
    pp_u32 difference = a.ms - b.ms;
    return difference != 0 && difference < 0x80000000u;
}
static int timely(struct pp_time time, struct pp_time now) {
    return time.ms - now.ms <= FUTURE_MS || now.ms - time.ms <= AGE_MS;
}
static int input_sane(const struct pp_input *input) {
    /* Same finite rotation bound as PlayerInput::rotation_is_sane. */
    return (input->rotation[0] & 0x7c00u) < (25u << 10)
        && (input->rotation[1] & 0x7c00u) < (25u << 10)
        && !(input->actions & ~ACTIONS);
}
static int same_input(const struct pp_input *a, const struct pp_input *b) {
    return a->time.ms == b->time.ms && a->rotation[0] == b->rotation[0]
        && a->rotation[1] == b->rotation[1] && a->actions == b->actions;
}
static int identity_sane(const struct pp_identity *identity) {
    return identity->sender < PP_PLAYERS && identity->recipient < PP_PLAYERS
        && identity->sender != identity->recipient;
}
static void wipe(struct pp_link *link) {
    volatile pp_u8 *bytes = (volatile pp_u8 *)link;
    for (pp_u32 i = 0; i < sizeof(*link); ++i) bytes[i] = 0;
    link->tag = PP_CLOSED;
}
static enum pp_result quarantine(struct pp_link *link) {
    struct pp_identity identity = link->data.open.identity;
    wipe(link);
    link->tag = PP_QUARANTINED;
    link->data.quarantined = identity;
    return PP_CONTRADICTION;
}
static int same_identity(const struct pp_identity *a, const struct pp_identity *b) {
    return a->sender == b->sender && a->recipient == b->recipient
        && equal(a->epoch, b->epoch, 16) && equal(a->key, b->key, 32);
}

int pp_encode(const struct pp_identity *identity, pp_u64 sequence,
              const struct pp_input *input, pp_u8 out[PP_WIRE_SIZE]) {
    if (!identity_sane(identity) || !input_sane(input)) return 0;
    out[0] = 'S'; out[1] = 'P'; out[2] = 'P'; out[3] = 1;
    out[4] = 1; out[5] = identity->sender; out[6] = identity->recipient; out[7] = 0;
    copy(out + 8, identity->epoch, 16);
    write64(out + 24, sequence);
    write32(out + 32, input->time.ms);
    write32(out + 36, input->rotation[0] | (pp_u32)input->rotation[1] << 16);
    write32(out + 40, input->actions);
    return pp_hmac_sha256(identity->key, out, 44, out + 44);
}

int pp_encode_probe(const struct pp_identity *identity, pp_u64 sequence, pp_u8 out[PP_WIRE_SIZE]) {
    const struct pp_input empty = {0};
    if (!pp_encode(identity,sequence,&empty,out)) return 0;
    out[4] = 2;
    return pp_hmac_sha256(identity->key,out,44,out+44);
}

static enum pp_result receive(struct pp_link *link, const struct pp_event *event) {
    const pp_u8 *bytes = event->data.receive.bytes;
    const struct pp_identity *identity = &link->data.open.identity;
    struct pp_time now = event->data.receive.now;
    if (event->data.receive.size != PP_WIRE_SIZE || !bytes) return PP_REJECTED;
    if (bytes[0] != 'S' || bytes[1] != 'P' || bytes[2] != 'P' || bytes[3] != 1
        || (bytes[4] != 1 && bytes[4] != 2) || bytes[5] != identity->sender
        || bytes[6] != identity->recipient || bytes[7] != 0
        || !equal(bytes + 8, identity->epoch, 16)) return PP_REJECTED;

    /* Bound cryptographic work even for a known endpoint sending garbage.
     * An invalid packet cannot update the sequence, floor, or hint history. */
    pp_u32 elapsed = now.ms - link->data.open.rate_time.ms;
    if (elapsed >= 0x80000000u) return PP_REJECTED;
    pp_u32 credits = link->data.open.credits;
    credits = elapsed >= BURST / RATE ? BURST : credits + elapsed * RATE;
    if (credits > BURST) credits = BURST;
    link->data.open.rate_time = now;
    link->data.open.credits = credits;
    if (credits < 1000) return PP_REJECTED;
    link->data.open.credits -= 1000;

    pp_u8 mac[32];
    if (!pp_hmac_sha256(identity->key, bytes, 44, mac)
        || !equal(mac, bytes + 44, 32)) return PP_REJECTED;
    pp_u64 sequence = read64(bytes + 24);
    if (link->data.open.sequence.tag == PP_SEQUENCED
        && sequence <= link->data.open.sequence.data.last) return PP_REJECTED;
    if (bytes[4] == 2) {
        for (pp_u32 i = 32; i < 44; ++i) if (bytes[i]) return PP_REJECTED;
        link->data.open.sequence.tag = PP_SEQUENCED;
        link->data.open.sequence.data.last = sequence;
        return PP_IGNORED; // authenticated NAT keepalive, never an input
    }
    struct pp_input input = {
        { read32(bytes + 32) },
        { (pp_u16)read32(bytes + 36), (pp_u16)(read32(bytes + 36) >> 16) },
        read32(bytes + 40)
    };
    if (!input_sane(&input) || !timely(input.time, now)
        || !after(input.time, link->data.open.floor)) return PP_REJECTED;
    for (pp_u32 i = 0; i < link->data.open.count; ++i) {
        const struct pp_input *old = &link->data.open.hints[i];
        if (old->time.ms == input.time.ms) {
            if (!same_input(old, &input)) return quarantine(link);
            link->data.open.sequence.tag = PP_SEQUENCED;
            link->data.open.sequence.data.last = sequence;
            return PP_IGNORED;
        }
    }
    /* No eviction of a live input: silently losing its rotation would change
     * the speculative path. The next frame will expire old candidates. */
    if (link->data.open.count == PP_HINTS) return PP_REJECTED;
    pp_u32 at = link->data.open.count++;
    while (at && after(link->data.open.hints[at - 1].time, input.time)) {
        link->data.open.hints[at] = link->data.open.hints[at - 1];
        --at;
    }
    link->data.open.hints[at] = input;
    link->data.open.sequence.tag = PP_SEQUENCED;
    link->data.open.sequence.data.last = sequence;
    return PP_CHANGED;
}

enum pp_result pp_transition(struct pp_link *link, const struct pp_event *event) {
    switch (event->kind) {
    case PP_RESET:
        wipe(link);
        return PP_CHANGED;
    case PP_INTRODUCE: {
        const struct pp_identity *identity = &event->data.introduce.identity;
        if (!identity_sane(identity)) return PP_REJECTED;
        /* Retrying an introduction must not reset replay protection or lift
         * quarantine. A server must issue a fresh epoch/key for a new link. */
        if (link->tag == PP_OPEN && same_identity(identity, &link->data.open.identity))
            return PP_IGNORED;
        if (link->tag == PP_QUARANTINED && same_identity(identity, &link->data.quarantined))
            return PP_REJECTED;
        wipe(link);
        link->tag = PP_OPEN;
        link->data.open.identity = *identity;
        link->data.open.floor = event->data.introduce.floor;
        link->data.open.rate_time = event->data.introduce.now;
        link->data.open.credits = BURST;
        link->data.open.sequence.tag = PP_FIRST_PACKET;
        return PP_CHANGED;
    }
    case PP_RECEIVE:
        return link->tag == PP_OPEN ? receive(link, event) : PP_REJECTED;
    case PP_CONFIRM: {
        if (link->tag != PP_OPEN) return PP_IGNORED;
        const struct pp_input *confirmed = &event->data.confirm;
        pp_u32 kept = 0, count = link->data.open.count;
        for (pp_u32 i = 0; i < count; ++i) {
            const struct pp_input *hint = &link->data.open.hints[i];
            if (hint->time.ms == confirmed->time.ms && !same_input(hint, confirmed))
                return quarantine(link);
            if (after(hint->time, confirmed->time)) link->data.open.hints[kept++] = *hint;
        }
        link->data.open.count = kept;
        if (after(confirmed->time, link->data.open.floor)) link->data.open.floor = confirmed->time;
        return kept != count ? PP_CHANGED : PP_IGNORED;
    }
    case PP_ADVANCE: {
        if (link->tag != PP_OPEN) return PP_IGNORED;
        struct pp_time floor = event->data.advance.floor, now = event->data.advance.now;
        if (after(floor, link->data.open.floor)) link->data.open.floor = floor;
        pp_u32 kept = 0, count = link->data.open.count;
        for (pp_u32 i = 0; i < count; ++i) {
            struct pp_input hint = link->data.open.hints[i];
            if (after(hint.time, link->data.open.floor) && timely(hint.time, now))
                link->data.open.hints[kept++] = hint;
        }
        link->data.open.count = kept;
        return kept != count ? PP_CHANGED : PP_IGNORED;
    }
    }
    return PP_REJECTED;
}

pp_u32 pp_frame(struct pp_link *link, struct pp_time floor, struct pp_time now,
                struct pp_input out[PP_HINTS]) {
    struct pp_event event = { .kind = PP_ADVANCE, .data.advance = {floor, now} };
    pp_transition(link, &event);
    if (link->tag != PP_OPEN) return 0;
    for (pp_u32 i = 0; i < link->data.open.count; ++i) out[i] = link->data.open.hints[i];
    return link->data.open.count;
}
