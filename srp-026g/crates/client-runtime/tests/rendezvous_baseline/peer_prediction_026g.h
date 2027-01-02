/* Optional, authenticated inputs received directly from one match peer.
 * These inputs never establish finality or enter the native received-input
 * timestamp list. The adapter must replay from confirmed history when the
 * returned speculative view changes. */
#ifndef PEER_PREDICTION_026G_H
#define PEER_PREDICTION_026G_H

typedef unsigned char pp_u8;
typedef unsigned short pp_u16;
typedef unsigned int pp_u32;
typedef unsigned long long pp_u64;

enum { PP_WIRE_SIZE = 76, PP_HINTS = 8, PP_PLAYERS = 20 };
struct pp_time { pp_u32 ms; };
struct pp_input { struct pp_time time; pp_u16 rotation[2]; pp_u32 actions; };
struct pp_identity { pp_u8 epoch[16], sender, recipient, key[32]; };

/* Implemented by the platform cryptography provider. Failure is rejection;
 * there is no unauthenticated fallback. Never implement this with a CRC. */
int pp_hmac_sha256(const pp_u8 key[32], const pp_u8 *, pp_u32, pp_u8 out[32]);
int pp_random(pp_u8 *, pp_u32);
int pp_decrypt_intro(const pp_u8 key[32], const pp_u8 packet[112], pp_u8 plain[64]);
void *pp_system_library(const pp_u16 *name);

struct pp_link {
    enum { PP_CLOSED, PP_OPEN, PP_QUARANTINED } tag;
    union {
        struct {
            struct pp_identity identity;
            struct pp_time floor, rate_time;
            pp_u32 credits;
            struct {
                enum { PP_FIRST_PACKET, PP_SEQUENCED } tag;
                union { pp_u64 last; } data;
            } sequence;
            pp_u32 count;
            struct pp_input hints[PP_HINTS];
        } open;
        /* A contradictory peer stays disabled until a new introduction. */
        struct pp_identity quarantined;
    } data;
};

enum pp_event_kind { PP_INTRODUCE, PP_RECEIVE, PP_CONFIRM, PP_ADVANCE, PP_RESET };
struct pp_event {
    enum pp_event_kind kind;
    union {
        struct { struct pp_identity identity; struct pp_time floor, now; } introduce;
        struct { const pp_u8 *bytes; pp_u32 size; struct pp_time now; } receive;
        struct pp_input confirm;
        struct { struct pp_time floor, now; } advance;
    } data;
};
enum pp_result { PP_IGNORED, PP_CHANGED, PP_REJECTED, PP_CONTRADICTION };

/* The sole state mutation API. The caller supplies the endpoint-bound link;
 * arbitrary packet fields must never select a native player or memory address.
 * PP_CHANGED / PP_CONTRADICTION require rebuilding the speculative view.
 * No pointers returned by this API refer into network receive storage. */
enum pp_result pp_transition(struct pp_link *, const struct pp_event *);

/* Expires candidates and copies a bounded view in one operation. The adapter
 * rebuilds each frame from confirmed history; hints are input events, not
 * velocities to repeat per frame. There is no separate expire-before-read
 * ordering requirement. */
pp_u32 pp_frame(struct pp_link *, struct pp_time floor, struct pp_time now,
                struct pp_input out[PP_HINTS]);

/* Emits the exact input, without quantization or time changes. The sender
 * sends the original input to the match server independently. */
int pp_encode(const struct pp_identity *, pp_u64 sequence,
              const struct pp_input *, pp_u8 out[PP_WIRE_SIZE]);
int pp_encode_probe(const struct pp_identity *, pp_u64 sequence, pp_u8 out[PP_WIRE_SIZE]);
#endif
