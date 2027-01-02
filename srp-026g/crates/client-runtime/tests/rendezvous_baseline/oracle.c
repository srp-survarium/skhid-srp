/* Execute frozen C rendezvous decisions, with OpenSSL HMAC and deterministic
 * boundary results. This does not test AES, sockets, native ABI or reentry. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <openssl/hmac.h>
#include "peer_prediction_runtime_026g.c"
static pp_u8 native[0x200000], core[0x19000], plain[64];
static pp_u32 wall, game, calls, failure;
static struct pp_identity identities[20];
static pp_u8 present[20];
static pp_u8 sends[8192]; static pp_u32 sent;
struct incoming { struct endpoint source; pp_u32 size; pp_u8 bytes[256]; };
static struct incoming incoming[40]; static pp_u32 count, cursor;
static void out(const void *p, size_t n) { if(fwrite(p,1,n,stdout)!=n) abort(); }
static void byte(pp_u8 v) { out(&v,1); }
static void word(pp_u32 v) { pp_u8 b[4]; put32(b,v); out(b,4); }
static void wide(pp_u64 v) { pp_u8 b[8]; put64(b,v); out(b,8); }
static void read_bytes(void *p, size_t n) { if(fread(p,1,n,stdin)!=n) abort(); }
static pp_u32 read_word(void) { pp_u8 p[4]; read_bytes(p,4); return u32(p); }
static pp_u64 read_wide(void) { pp_u8 p[8]; read_bytes(p,8); return u64(p); }
static pp_u32 WINAPI clock_fn(void) { return wall; }
static int WINAPI close_fn(pp_u32 socket) { (void)socket; return 0; }
static pp_u32 WINAPI socket_fn(int a,int b,int c) { (void)a;(void)b;(void)c;return 42; }
static int WINAPI control_fn(pp_u32 a,pp_u32 b,pp_u32 *c) { (void)a;(void)b;(void)c;return 0; }
static int WINAPI resolve_fn(const char *a,const char *b,const struct address_info *c,struct address_info **d) {
    (void)a;(void)b;(void)c;
    static struct endpoint ep={.family=2,.ip={127,0,0,1}};
    static struct address_info info={.family=2,.length=16,.address=&ep};
    *d=&info; return 0;
}
static void WINAPI free_fn(struct address_info *p) { (void)p; }
static int WINAPI send_fn(pp_u32 socket,const void *data,int size,int flags,const struct endpoint *ep,int n) {
    (void)socket;(void)flags;(void)ep;(void)n;
    if(size!=88 || sent+88>sizeof(sends)) abort();
    memcpy(sends+sent,data,88);sent+=88; return size;
}
static int WINAPI receive_fn(pp_u32 socket,void *data,int size,int flags,struct endpoint *ep,int *n) {
    (void)socket;(void)flags;(void)n;
    if(cursor==count) return -1;
    struct incoming *p=&incoming[cursor++];
    if(p->size>(pp_u32)size) return -1;
    memcpy(data,p->bytes,p->size);*ep=p->source;return (int)p->size;
}
static const pp_u16 *WINAPI command_line(void) {
    static const pp_u16 line[]={'-','p','e','e','r','_','p','r','e','d','i','c','t','i','o','n',0};return line;
}
void *engine_get_module_handle_w(const pp_u16 *s) { (void)s;return (void *)1; }
void *engine_get_proc_address(void *p,const char *s) { (void)p;return !strcmp(s,"GetCommandLineW")?(void *)command_line:0; }
pp_u32 engine_get_current_thread_id(void) { return 1; }
void engine_active_player(void *a,pp_u32 *b,pp_u32 c) { (void)a;(void)c;*b=0; }
void engine_release_object(void *a,void *b) { (void)a;(void)b;abort(); }
void *pp_system_library(const pp_u16 *s) { (void)s;return 0; }
void pp_restore(void *p) { (void)p; }
int pp_random(pp_u8 *p,pp_u32 n) { memset(p,0x5a,n);return 1; }
int pp_hmac_sha256(const pp_u8 key[32],const pp_u8 *p,pp_u32 n,pp_u8 out[32]) {
    if(++calls==failure) return 0;
    unsigned length=32;return HMAC(EVP_sha256(),key,32,p,n,out,&length)!=0 && length==32;
}
int pp_decrypt_intro(const pp_u8 key[32],const pp_u8 packet[112],pp_u8 result[64]) {
    (void)key;(void)packet;
    if(++calls==failure) return 0;
    memcpy(result,plain,64);return 1;
}
unsigned int pp_rust_peer(unsigned int command,unsigned int player,unsigned char *request) {
    if(command<=1) { memset(present,0,sizeof(present));put64(request,1);return 1; }
    if(command!=2) return 0; /* peer codec separately compared with frozen C */
    if(player>=20) abort();
    unsigned result=present[player]&&!memcmp(&identities[player],request+8,50)?2:1;
    memcpy(&identities[player],request+8,50);present[player]=1;return result;
}
static void snapshot(void) {
    byte((pp_u8)match.tag);byte((pp_u8)login.tag);
    if(login.tag==LOGIN_READY) {
        word(login.data.ready.credentials.session);
        byte(login.data.ready.requests.tag==SEQUENCE_NEXT);
        if(login.data.ready.requests.tag==SEQUENCE_NEXT) wide(login.data.ready.requests.data.next);
    }
    if(match.tag==MATCH_RUNNING) {
        word(match.data.running.hello_at);word(match.data.running.controls_at);word(match.data.running.controls_credit);
        byte(match.data.running.hello.tag==HELLO_WAITING);
        if(match.data.running.hello.tag==HELLO_WAITING) out(match.data.running.hello.data.packet,88);
        byte(match.data.running.control.tag==CONTROL_SEEN);
        if(match.data.running.control.tag==CONTROL_SEEN) wide(match.data.running.control.data.last);
        for(unsigned i=0;i<20;++i) {
            struct peer *p=&match.data.running.peers[i];byte(p->tag==PEER_INTRODUCED);
            if(p->tag==PEER_INTRODUCED) {
                out(p->data.introduced.endpoint.ip,4);out(&p->data.introduced.endpoint.port,2);
                word(p->data.introduced.introduced);
            }
        }
    }
    word(calls);word(sent);out(sends,sent);
}
int main(void) {
    io.tag=IO_READY;io.data.ready.clock=clock_fn;io.data.ready.close=close_fn;
    io.data.ready.socket=socket_fn;io.data.ready.control=control_fn;
    io.data.ready.resolve=resolve_fn;io.data.ready.free_address=free_fn;
    io.data.ready.send=send_fn;io.data.ready.receive=receive_fn;
    int op;
    while((op=getchar())!=EOF) {
        sent=calls=failure=0;
        switch(op) {
        case 0: { pp_u8 bytes[256];pp_u32 size=read_word();if(size>256)abort();read_bytes(bytes,size);pp_tls_reply(bytes,size);break; }
        case 1: { pp_u32 session=read_word(),id=read_word();pp_connect(native,"test",1234,id,session);break; }
        case 2: {
            wall=read_word();pp_u8 local;read_bytes(&local,1);pp_u8 instance[16];read_bytes(instance,16);
            if(match.tag!=MATCH_CONNECTING)break;
            struct connection connection=match.data.connecting;wipe(&match.data,sizeof(match.data));
            match.data.running.connection=connection;match.data.running.core=core;
            match.data.running.local=local;copy(match.data.running.instance,instance,16);
            match.data.running.hello_at=wall-1000;match.data.running.controls_at=wall;
            match.data.running.controls_credit=32000;match.tag=MATCH_RUNNING;break;
        }
        case 3:
            if(match.tag==MATCH_RUNNING) {
                struct connection connection=match.data.running.connection;
                stop_peers(connection.peer_epoch);wipe(&match.data,sizeof(match.data));
                match.data.connecting=connection;match.tag=MATCH_CONNECTING;
            }
            break;
        case 4: pp_disconnect(native);break;
        case 5:
            wall=read_word();game=read_word();failure=read_word();read_bytes(plain,64);count=read_word();cursor=0;
            if(count>40)abort();
            for(pp_u32 i=0;i<count;++i) {
                incoming[i].source.family=2;read_bytes(incoming[i].source.ip,4);read_bytes(&incoming[i].source.port,2);
                incoming[i].size=read_word();if(incoming[i].size>128)abort();read_bytes(incoming[i].bytes,incoming[i].size);
            }
            pp_pump(core,game);break;
        case 6: login.data.ready.requests.tag=SEQUENCE_NEXT;login.data.ready.requests.data.next=read_wide();break;
        default: abort();
        }
        snapshot();
    }
    return 0;
}
