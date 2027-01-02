/* Game-thread-owned optional UDP channel. The TLS callback publishes only a
 * credential mailbox; it never accesses the socket, peers or game objects. */
#include "peer_prediction_runtime_026g.h"
#include "engine_026g.h"
#include "arena_exports_026g.h"

#define WINAPI __attribute__((stdcall))
struct endpoint { pp_u16 family, port; pp_u8 ip[4], zero[8]; };
struct address_info {
    int flags, family, kind, protocol;
    pp_u32 length;
    char *name;
    struct endpoint *address;
    struct address_info *next;
};
static struct {
    enum { IO_NEW, IO_READY, IO_FAILED } tag;
    union { struct {
        pp_u32 (WINAPI *socket)(int, int, int);
        int (WINAPI *close)(pp_u32);
        int (WINAPI *control)(pp_u32, pp_u32, pp_u32 *);
        int (WINAPI *send)(pp_u32, const void *, int, int, const struct endpoint *, int);
        int (WINAPI *receive)(pp_u32, void *, int, int, struct endpoint *, int *);
        int (WINAPI *resolve)(const char *, const char *, const struct address_info *, struct address_info **);
        void (WINAPI *free_address)(struct address_info *);
        pp_u32 (WINAPI *clock)(void);
    } ready; } data;
} io;

static void copy(void *to, const void *from, pp_u32 n) {
    pp_u8 *d = to; const pp_u8 *s = from;
    for (pp_u32 i = 0; i < n; ++i) d[i] = s[i];
}
static void wipe(void *memory, pp_u32 size) {
    volatile pp_u8 *p = memory;
    for (pp_u32 i = 0; i < size; ++i) p[i] = 0;
}
static int equal(const void *a, const void *b, pp_u32 n) {
    const pp_u8 *x = a, *y = b; pp_u32 d = 0;
    for (pp_u32 i = 0; i < n; ++i) d |= x[i] ^ y[i];
    return !d;
}
static pp_u32 u32(const void *at) {
    const pp_u8 *p = at;
    return p[0] | (pp_u32)p[1]<<8 | (pp_u32)p[2]<<16 | (pp_u32)p[3]<<24;
}
static void put32(pp_u8 *p, pp_u32 n) { for (pp_u32 i=0;i<4;++i) p[i]=(pp_u8)(n>>(8*i)); }
static pp_u64 u64(const pp_u8 *p) { return u32(p) | (pp_u64)u32(p+4)<<32; }
static void put64(pp_u8 *p, pp_u64 n) { put32(p,(pp_u32)n); put32(p+4,(pp_u32)(n>>32)); }
static int later(pp_u32 a, pp_u32 b) { return a != b && a-b < 0x80000000u; }

struct sequence {
    enum { SEQUENCE_NEXT, SEQUENCE_EXHAUSTED } tag;
    union { pp_u64 next; } data;
};
static int reserve(struct sequence *sequence, pp_u64 *out) {
    if (sequence->tag != SEQUENCE_NEXT) return 0;
    *out = sequence->data.next;
    if (*out == ~(pp_u64)0) sequence->tag = SEQUENCE_EXHAUSTED;
    else ++sequence->data.next;
    return 1;
}
struct credentials { pp_u32 session; pp_u8 key[32]; };
static struct {
    pp_u32 lock;
    enum { MAIL_EMPTY, MAIL_CLEAR, MAIL_CREDENTIALS } tag;
    union { struct credentials credentials; } data;
} mailbox;
static struct {
    enum { LOGIN_EMPTY, LOGIN_READY } tag;
    union { struct { struct credentials credentials; struct sequence requests; } ready; } data;
} login;

struct peer {
    enum { PEER_EMPTY, PEER_INTRODUCED } tag;
    union { struct {
        struct endpoint endpoint;
        pp_u32 introduced;
    } introduced; } data;
};
struct connection {
    void *client;
    pp_u32 match, socket, thread;
    pp_u64 peer_epoch;
    struct endpoint server;
};
static struct {
    enum { MATCH_OFF, MATCH_CONNECTING, MATCH_RUNNING } tag;
    union {
        struct connection connecting;
        struct {
            struct connection connection;
            void *core;
            pp_u8 local, generation, instance[16];
            pp_u32 resync, hello_at, sent_at, controls_at, controls_credit;
            struct { enum { NO_INPUT, INPUT_SENT } tag; union { pp_u32 time; } data; } published;
            struct { enum { CONTROL_FIRST, CONTROL_SEEN } tag; union { pp_u64 last; } data; } control;
            struct { enum { HELLO_NONE, HELLO_WAITING } tag; union { pp_u8 packet[88]; } data; } hello;
            struct peer peers[PP_PLAYERS];
        } running;
    } data;
} match;

void pp_tls_reply(const pp_u8 *bytes, pp_u32 size) {
    if (__atomic_exchange_n(&mailbox.lock, 1, __ATOMIC_ACQUIRE)) return;
    wipe(&mailbox.data, sizeof(mailbox.data));
    mailbox.tag = MAIL_CLEAR;
    if (size == 47 && bytes[0] == 8 && equal(bytes+11, "SPK1", 4)) {
        mailbox.data.credentials.session = u32(bytes+1);
        copy(mailbox.data.credentials.key, bytes+15, 32);
        mailbox.tag = MAIL_CREDENTIALS;
    }
    __atomic_store_n(&mailbox.lock, 0, __ATOMIC_RELEASE);
}

static int initialize_io(void) {
    if (io.tag != IO_NEW) return io.tag == IO_READY;
    io.tag = IO_FAILED;
    static const pp_u16 library[] = {'w','s','2','_','3','2','.','d','l','l',0};
    static const pp_u16 kernel[] = {'k','e','r','n','e','l','3','2','.','d','l','l',0};
    void *module = pp_system_library(library);
    void *k = engine_get_module_handle_w(kernel);
    if (!module || !k) return 0;
    int (WINAPI *startup)(pp_u16, void *) = (void *)engine_get_proc_address(module, "WSAStartup");
#define RESOLVE(field, name) io.data.ready.field = (void *)engine_get_proc_address(module, name); if (!io.data.ready.field) return 0
    RESOLVE(socket, "socket"); RESOLVE(close, "closesocket"); RESOLVE(control, "ioctlsocket");
    RESOLVE(send, "sendto"); RESOLVE(receive, "recvfrom");
    RESOLVE(resolve, "getaddrinfo"); RESOLVE(free_address, "freeaddrinfo");
#undef RESOLVE
    io.data.ready.clock = (void *)engine_get_proc_address(k, "GetTickCount");
    if (!startup || !io.data.ready.clock) return 0;
    pp_u8 data[512];
    if (startup(0x202, data)) return 0;
    io.tag = IO_READY;
    return 1;
}

static int enabled(void) {
    static enum { OPTION_UNKNOWN, OPTION_OFF, OPTION_ON } option;
    if (option != OPTION_UNKNOWN) return option == OPTION_ON;
    option=OPTION_OFF;
    static const pp_u16 kernel[]={'k','e','r','n','e','l','3','2','.','d','l','l',0};
    void *module=engine_get_module_handle_w(kernel);
    if (!module) return 0;
    const pp_u16 *(WINAPI *command_line)(void)=(void *)engine_get_proc_address(module,"GetCommandLineW");
    if (!command_line) return 0;
    const pp_u16 *line=command_line();
    static const char flag[]="-peer_prediction";
    for (pp_u32 i=0;i<32768 && line[i];++i) {
        if (i && line[i-1]!=' ' && line[i-1]!='\t') continue;
        pp_u32 j=0;
        while (j<sizeof(flag)-1 && i+j<32768 && line[i+j]==(pp_u16)flag[j]) ++j;
        if (j==sizeof(flag)-1 && (!line[i+j] || line[i+j]==' ' || line[i+j]=='\t')) {
            option=OPTION_ON; return 1;
        }
    }
    return 0;
}

static int same_epoch(pp_u64 epoch) {
    if (match.tag == MATCH_OFF) return 0;
    const struct connection *c=match.tag==MATCH_CONNECTING ? &match.data.connecting : &match.data.running.connection;
    return c->peer_epoch==epoch && c->thread==engine_get_current_thread_id();
}
static void stop_peers(pp_u64 epoch) {
    pp_u8 request[8]; put64(request,epoch); pp_rust_peer(1,0,request);
}
static int start_peers(pp_u64 *epoch) {
    pp_u8 request[8]={0};
    if (!pp_rust_peer(0,0,request)) return 0;
    *epoch=u64(request); return 1;
}
void pp_disconnect(void *client) {
    if (match.tag == MATCH_OFF) return;
    struct connection c=match.tag==MATCH_CONNECTING ? match.data.connecting : match.data.running.connection;
    if (c.client != client || c.thread != engine_get_current_thread_id()) return;
    if (match.tag == MATCH_RUNNING) pp_restore(match.data.running.core);
    if (!same_epoch(c.peer_epoch)) return; // a reentrant lifecycle already retired it
    stop_peers(c.peer_epoch);
    wipe(&match,sizeof(match));
    io.data.ready.close(c.socket);
}

void pp_connect(void *client, const char *host, pp_u32 port, pp_u32 id, pp_u32 session) {
    if (!enabled()) return;
    port=(pp_u16)port; // the native ABI defines only the low u16 of this slot
    if (match.tag != MATCH_OFF) {
        struct connection *c = match.tag == MATCH_CONNECTING ? &match.data.connecting : &match.data.running.connection;
        pp_disconnect(c->client);
        if (match.tag != MATCH_OFF) return;
    }
    if (!__atomic_exchange_n(&mailbox.lock, 1, __ATOMIC_ACQUIRE)) {
        if (mailbox.tag != MAIL_EMPTY) {
            wipe(&login, sizeof(login));
            if (mailbox.tag == MAIL_CREDENTIALS) {
                login.data.ready.credentials = mailbox.data.credentials;
                login.tag = LOGIN_READY;
            }
            wipe(&mailbox.data, sizeof(mailbox.data));
            mailbox.tag = MAIL_EMPTY;
        }
        __atomic_store_n(&mailbox.lock, 0, __ATOMIC_RELEASE);
    }
    if (login.tag != LOGIN_READY || login.data.ready.credentials.session != session
        || !port || !initialize_io()) return;
    struct address_info hints = { .family=2, .kind=2, .protocol=17 }, *addresses=0;
    // Resolution happens once while connecting, never in the frame pump.
    if (io.data.ready.resolve(host, 0, &hints, &addresses)) return;
    struct endpoint endpoint = {0};
    if (addresses && addresses->family == 2 && addresses->length == sizeof(endpoint))
        endpoint = *addresses->address;
    io.data.ready.free_address(addresses);
    if (endpoint.family != 2) return;
    endpoint.port = (pp_u16)((port >> 8) | (port << 8));
    pp_u32 socket = io.data.ready.socket(2,2,17), nonblocking=1;
    if (socket == ~0u) return; // Parse Winsock's INVALID_SOCKET at the boundary.
    if (io.data.ready.control(socket, 0x8004667eu, &nonblocking)) {
        io.data.ready.close(socket); return;
    }
    pp_u64 epoch;
    if (!start_peers(&epoch)) { io.data.ready.close(socket); return; }
    match.tag = MATCH_CONNECTING;
    match.data.connecting = (struct connection){client,id,socket,engine_get_current_thread_id(),epoch,endpoint};
}

void pp_ready(void *client) {
    if (match.tag != MATCH_CONNECTING || match.data.connecting.client != client
        || match.data.connecting.thread != engine_get_current_thread_id()) return;
    pp_u8 *native = client;
    pp_u8 *pvp = *(pp_u8 **)(native+0x1f1c40);
    pp_u8 local = native[0x1f1c44];
    if (!pvp || local >= PP_PLAYERS) { pp_disconnect(client); return; }
    struct connection connection = match.data.connecting;
    pp_u8 instance[16];
    if (!pp_random(instance,16)) {
        if (same_epoch(connection.peer_epoch)) pp_disconnect(client);
        return;
    }
    if (!same_epoch(connection.peer_epoch) || match.tag != MATCH_CONNECTING) return;
    wipe(&match.data, sizeof(match.data));
    match.data.running.connection = connection;
    match.data.running.core = pvp+0x1f8;
    match.data.running.local = local;
    match.data.running.generation = native[0x1f1c68];
    match.data.running.resync = u32(pvp+0x1f8+0x18fd4);
    copy(match.data.running.instance,instance,16);
    match.data.running.hello_at = io.data.ready.clock()-1000;
    match.data.running.controls_at = io.data.ready.clock();
    match.data.running.controls_credit = 32000;
    match.tag = MATCH_RUNNING;
}

static int owns(void *core) {
    return match.tag == MATCH_RUNNING && match.data.running.core == core
        && match.data.running.connection.thread == engine_get_current_thread_id();
}
static void send_to(const struct endpoint *endpoint, const void *bytes, pp_u32 size) {
    io.data.ready.send(match.data.running.connection.socket,bytes,(int)size,0,endpoint,sizeof(*endpoint));
}
static void control(const pp_u8 *packet, pp_u32 size, pp_u32 wall, pp_u32 game) {
    const pp_u64 owner_epoch=match.data.running.connection.peer_epoch;
    const struct credentials *credential = &login.data.ready.credentials;
    if (size == 88 && equal(packet,"SPQ1",4) && match.data.running.hello.tag == HELLO_WAITING) {
        pp_u8 hello[88], tag[32];
        copy(hello,match.data.running.hello.data.packet,88);
        if (!equal(packet+4,hello+4,32) || !pp_hmac_sha256(credential->key,packet,56,tag)
            || !equal(tag,packet+56,32)) return;
        copy(hello+36,packet+36,20);
        int signed_hello=pp_hmac_sha256(credential->key,hello,56,hello+56);
        if (!same_epoch(owner_epoch) || match.tag!=MATCH_RUNNING) return;
        if (signed_hello) {
            copy(match.data.running.hello.data.packet,hello,88);
            send_to(&match.data.running.connection.server,hello,88);
        }
    } else if (size == 112 && equal(packet,"SPC1",4)
        && u32(packet+4) == credential->session && equal(packet+16,match.data.running.instance,16)) {
        pp_u64 sequence = u64(packet+8);
        if (match.data.running.control.tag == CONTROL_SEEN && sequence <= match.data.running.control.data.last) return;
        pp_u8 plain[64];
        if (!pp_decrypt_intro(credential->key,packet,plain)) return;
        if (!same_epoch(owner_epoch) || match.tag != MATCH_RUNNING) { wipe(plain,64); return; }
        pp_u8 local=plain[4], remote=plain[5];
        if (u32(plain) != match.data.running.connection.match || local != match.data.running.local
            || remote >= PP_PLAYERS || remote == local || plain[6] || plain[7] || plain[14] || plain[15]
            || !(plain[12]|plain[13]) || !plain[8] || plain[8] >= 224) { wipe(plain,64); return; }
        struct peer *peer = &match.data.running.peers[remote];
        pp_u8 request[66]={0};
        put64(request,owner_epoch); copy(request+8,plain+16,16);
        request[24]=remote; request[25]=local; copy(request+26,plain+32,32);
        put32(request+58,game-150); put32(request+62,game);
        pp_u32 introduced=pp_rust_peer(2,remote,request);
        wipe(request,sizeof(request));
        if (!introduced || !same_epoch(owner_epoch) || match.tag != MATCH_RUNNING) { wipe(plain,64); return; }
        if (introduced==1) { wipe(peer,sizeof(*peer)); peer->tag=PEER_INTRODUCED; }
        peer->data.introduced.endpoint.family=2;
        copy(peer->data.introduced.endpoint.ip,plain+8,4);
        copy(&peer->data.introduced.endpoint.port,plain+12,2);
        peer->data.introduced.introduced=wall;
        match.data.running.control.tag=CONTROL_SEEN;
        match.data.running.control.data.last=sequence;
        wipe(plain,64);
    }
}

void pp_match_lifecycle(void *core, enum pp_core_event event) {
    if (!owns(core)) return;
    struct connection connection=match.data.running.connection;
    stop_peers(connection.peer_epoch);
    wipe(&match.data,sizeof(match.data));
    switch (event) {
    case PP_CORE_RESET:
        if (!start_peers(&connection.peer_epoch)) {
            match.tag=MATCH_OFF; io.data.ready.close(connection.socket); return;
        }
        match.tag=MATCH_CONNECTING; match.data.connecting=connection;
        // Rotate even when the native reset leaves resync/generation equal.
        // A later resync change may rotate again; no old peer keys survive.
        pp_ready(connection.client);
        break;
    case PP_CORE_DESTROY:
        match.tag=MATCH_OFF;
        io.data.ready.close(connection.socket);
        break;
    }
}

int pp_pump(void *core, pp_u32 game) {
    if (!owns(core)) return 0;
    pp_u8 *client=match.data.running.connection.client;
    pp_u32 resync=u32((pp_u8 *)core+0x18fd4);
    if (client[0x1f1c68] != match.data.running.generation || resync != match.data.running.resync) {
        pp_match_lifecycle(core,PP_CORE_RESET);
        if (!owns(core)) return 0;
    }
    if (((pp_u8 *)core)[0x18fdf]) return 0;
    const pp_u64 pump_epoch=match.data.running.connection.peer_epoch;
    pp_u32 wall=io.data.ready.clock();
    pp_u32 elapsed=wall-match.data.running.controls_at;
    match.data.running.controls_at=wall;
    pp_u32 credits=match.data.running.controls_credit;
    credits=elapsed>=500 ? 32000 : credits+elapsed*64;
    match.data.running.controls_credit=credits>32000 ? 32000:credits;
    if (wall-match.data.running.hello_at >= 1000) {
        match.data.running.hello_at=wall;
        pp_u64 sequence;
        if (reserve(&login.data.ready.requests,&sequence)) {
            pp_u8 hello[88];
            wipe(hello,88); copy(hello,"SPH1",4);
            put32(hello+4,login.data.ready.credentials.session);
            put32(hello+8,match.data.running.connection.match);
            copy(hello+12,match.data.running.instance,16); put64(hello+28,sequence);
            int signed_hello=pp_hmac_sha256(login.data.ready.credentials.key,hello,56,hello+56);
            if (!pp_peer_current(core,pump_epoch)) return 0;
            copy(match.data.running.hello.data.packet,hello,88);
            match.data.running.hello.tag=HELLO_WAITING;
            if (signed_hello)
                send_to(&match.data.running.connection.server,hello,88);
            if (!pp_peer_current(core,pump_epoch)) return 0;
        }
        for (pp_u32 place=0;place<PP_PLAYERS;++place) {
            struct peer *peer=&match.data.running.peers[place];
            if (peer->tag != PEER_INTRODUCED || wall-peer->data.introduced.introduced >= 10000
                ) continue;
            pp_u64 epoch=match.data.running.connection.peer_epoch;
            pp_u8 request[84]={0}; put64(request,epoch);
            if (pp_rust_peer(8,place,request) && same_epoch(epoch) && match.tag==MATCH_RUNNING)
                send_to(&peer->data.introduced.endpoint,request+8,PP_WIRE_SIZE);
            if (!same_epoch(epoch) || match.tag!=MATCH_RUNNING) return 0;
        }
    }
    pp_u32 controls=0;
    for (pp_u32 i=0;i<32;++i) {
        pp_u8 packet[128]; struct endpoint source={0}; int address_size=sizeof(source);
        int size=io.data.ready.receive(match.data.running.connection.socket,packet,sizeof(packet),0,&source,&address_size);
        if (!pp_peer_current(core,pump_epoch)) return 0;
        if (size < 0) break;
        if (address_size != sizeof(source) || source.family != 2) continue;
        if (equal(&source,&match.data.running.connection.server,8)) {
            if (controls++ < 2 && match.data.running.controls_credit >= 1000) {
                match.data.running.controls_credit-=1000;
                control(packet,(pp_u32)size,wall,game);
                if (!pp_peer_current(core,pump_epoch)) return 0;
            }
            continue;
        }
        if (size != PP_WIRE_SIZE) continue;
        for (pp_u32 place=0;place<PP_PLAYERS;++place) {
            struct peer *peer=&match.data.running.peers[place];
            if (peer->tag != PEER_INTRODUCED || wall-peer->data.introduced.introduced >= 10000
                || !equal(&source,&peer->data.introduced.endpoint,8)) continue;
            pp_u64 epoch=match.data.running.connection.peer_epoch;
            pp_u8 request[88]; put64(request,epoch); put32(request+8,game); copy(request+12,packet,PP_WIRE_SIZE);
            pp_rust_peer(3,place,request);
            if (!same_epoch(epoch) || match.tag!=MATCH_RUNNING) return 0;
        }
    }
    return 1;
}

int pp_peer_available(void *core, pp_u32 place) {
    if (!owns(core) || place >= PP_PLAYERS || place == match.data.running.local) return 0;
    struct peer *peer=&match.data.running.peers[place];
    if (peer->tag != PEER_INTRODUCED || io.data.ready.clock()-peer->data.introduced.introduced >= 10000) return 0;
    pp_u64 epoch=match.data.running.connection.peer_epoch;
    unsigned int active=0;
    engine_active_player(match.data.running.connection.client,&active,place);
    if (!active) return 0;
    // get_active_player returns an owning intrusive reference, not a borrow.
    // Release it before returning eligibility; never retain raw game
    // pointers across a frame or leak a reference on every packet.
    pp_u32 *references=(pp_u32 *)(active+0xd0);
    if (__atomic_sub_fetch(references,1,__ATOMIC_ACQ_REL)==0)
        engine_release_object((void *)active,references);
    return owns(core) && same_epoch(epoch);
}

int pp_peer_capture(void *core, pp_u64 *epoch) {
    if (!owns(core)) return 0;
    *epoch=match.data.running.connection.peer_epoch; return 1;
}
int pp_peer_current(void *core, pp_u64 epoch) { return owns(core) && same_epoch(epoch); }
pp_u32 pp_peer_status(void *core, pp_u32 place) {
    if (!pp_peer_available(core,place)) return 0;
    pp_u8 request[8]; put64(request,match.data.running.connection.peer_epoch);
    return pp_rust_peer(6,place,request);
}
pp_u32 pp_peer_frame(void *core, pp_u32 place, pp_u32 floor, pp_u32 now, struct pp_input out[PP_HINTS]) {
    if (!owns(core) || place>=PP_PLAYERS) return 0;
    pp_u8 request[112]={0}; put64(request,match.data.running.connection.peer_epoch);
    put32(request+8,floor); put32(request+12,now);
    pp_u32 count=pp_rust_peer(4,place,request);
    if (count>PP_HINTS) __builtin_trap();
    copy(out,request+16,count*sizeof(*out)); return count;
}
enum pp_result pp_peer_confirm(void *core, pp_u32 place, const struct pp_input *input) {
    if (!pp_peer_available(core,place)) return PP_IGNORED;
    pp_u8 request[20]; put64(request,match.data.running.connection.peer_epoch);
    copy(request+8,input,12);
    pp_u32 result=pp_rust_peer(5,place,request);
    return result>=1 && result<=4 ? (enum pp_result)(result-1) : PP_IGNORED;
}
void pp_publish(void *core, const pp_u8 *native, pp_u32 precise) {
    if (!owns(core) || (pp_u8)precise || native[12] != match.data.running.local) return;
    pp_u32 time=u32(native+8), wall=io.data.ready.clock();
    if (time%50 || wall-match.data.running.sent_at < 25
        || (match.data.running.published.tag == INPUT_SENT && !later(time,match.data.running.published.data.time))) return;
    struct pp_input input={{time},{(pp_u16)u32(native),(pp_u16)(u32(native)>>16)},u32(native+4) | (native[13] ? 0x80000000u:0)};
    match.data.running.published.tag=INPUT_SENT; match.data.running.published.data.time=time;
    match.data.running.sent_at=wall;
    pp_u64 epoch=match.data.running.connection.peer_epoch;
    for (pp_u32 place=0;place<PP_PLAYERS;++place) {
        if (!pp_peer_available(core,place)) { if (!pp_peer_current(core,epoch)) return; continue; }
        struct peer *peer=&match.data.running.peers[place];
        pp_u8 request[96]={0}; put64(request,epoch); copy(request+8,&input,12);
        if (pp_rust_peer(7,place,request) && pp_peer_current(core,epoch))
            send_to(&peer->data.introduced.endpoint,request+20,PP_WIRE_SIZE);
        if (!pp_peer_current(core,epoch)) return;
    }
}
