#ifndef PEER_PREDICTION_RUNTIME_026G_H
#define PEER_PREDICTION_RUNTIME_026G_H
#include "peer_prediction_026g.h"
void pp_tls_reply(const pp_u8 *, pp_u32);
void pp_connect(void *client, const char *host, pp_u32 port, pp_u32 match, pp_u32 session);
void pp_ready(void *client);
void pp_disconnect(void *client);
enum pp_core_event { PP_CORE_RESET, PP_CORE_DESTROY };
void pp_core_lifecycle(void *core, enum pp_core_event event);
void pp_match_lifecycle(void *core, enum pp_core_event event);
/* True only for the running match's unfrozen core on its owning thread. */
int pp_pump(void *core, pp_u32 game_time);
int pp_peer_available(void *core, pp_u32 player);
int pp_peer_capture(void *core, pp_u64 *epoch);
int pp_peer_current(void *core, pp_u64 epoch);
pp_u32 pp_peer_status(void *core, pp_u32 player);
/* frame is called only after available/current, before any further engine call. */
pp_u32 pp_peer_frame(void *core, pp_u32 player, pp_u32 floor, pp_u32 now, struct pp_input out[PP_HINTS]);
enum pp_result pp_peer_confirm(void *core, pp_u32 player, const struct pp_input *input);
/* pp_rust_peer generated arena ABI: three dwords, synchronous private buffer.
 * Every buffer begins with LE64 owner epoch (START writes it). Commands/sizes:
 * 0 START/8, 1 STOP/8, 2 INTRO/66 (identity50,floor4,now4),
 * 3 RECEIVE/88 (now4,packet76), 4 FRAME/112 (floor4,now4,out96),
 * 5 CONFIRM/20 (input12), 6 STATUS/8, 7 ENCODE/96 (input12,out76),
 * 8 PROBE/84 (out76). All buffers are initialized, uniquely owned stack bytes.
 * INTRO key bytes 26..58 are consumed; caller wipes the entire request too.
 * STATUS: 0=unavailable, 1=closed, 2=open, 3=quarantined.
 * INTRO: 0=refused, 1=new, 2=refresh. RECEIVE/CONFIRM: pp_result+1, 0=stale.
 * ENCODE/PROBE: 1=output ready; FRAME: count 0..8; START/STOP: 1=accepted.
 */
void pp_publish(void *core, const pp_u8 *native_input, pp_u32 precise);
void pp_restore(void *core);
void pp_move(void *core, pp_u32 time, pp_u32 render);
int pp_inserting(void *core, pp_u32 player, pp_u32 time);
#endif
