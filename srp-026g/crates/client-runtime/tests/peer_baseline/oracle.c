/* Binary trace oracle. The adjacent baseline machine/header are unchanged.
 * Real OpenSSL HMAC, with explicit provider-failure injection by call number. */
#include "peer_prediction_026g.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <openssl/evp.h>
#include <openssl/hmac.h>
static unsigned calls, fail, public_view;
int pp_hmac_sha256(const pp_u8 key[32], const pp_u8 *bytes, pp_u32 size, pp_u8 out[32]) {
    unsigned length = 0;
    if (++calls == fail) return 0;
    return HMAC(EVP_sha256(), key, 32, bytes, size, out, &length) && length == 32;
}
static pp_u8 byte(void) { int b=getchar(); assert(b!=EOF); return (pp_u8)b; }
static void read_bytes(pp_u8 *out, size_t n) { assert(fread(out,1,n,stdin)==n); }
static pp_u32 word(void) {
    pp_u32 v=0; for(unsigned i=0;i<4;++i) v|=(pp_u32)byte()<<(8*i); return v;
}
static pp_u64 wide(void) { pp_u64 lo=word(); return lo | (pp_u64)word()<<32; }
static void put_word(pp_u32 v) { for(unsigned i=0;i<4;++i) putchar((pp_u8)(v>>(8*i))); }
static void put_wide(pp_u64 v) { put_word((pp_u32)v); put_word((pp_u32)(v>>32)); }
static struct pp_identity identity(void) {
    struct pp_identity id;
    read_bytes(id.epoch,16); id.sender=byte(); id.recipient=byte(); read_bytes(id.key,32);
    return id;
}
static struct pp_input input(void) {
    struct pp_input in; in.time.ms=word(); pp_u32 rot=word();
    in.rotation[0]=(pp_u16)rot; in.rotation[1]=(pp_u16)(rot>>16); in.actions=word(); return in;
}
static void put_identity(struct pp_identity id) {
    fwrite(id.epoch,1,16,stdout); putchar(id.sender); putchar(id.recipient); fwrite(id.key,1,32,stdout);
}
static void put_input(struct pp_input in) {
    put_word(in.time.ms); put_word(in.rotation[0] | (pp_u32)in.rotation[1]<<16); put_word(in.actions);
}
static void snapshot(struct pp_link *link, int result) {
    struct pp_identity empty={0}; struct pp_input nothing={0};
    putchar(result); putchar(calls); putchar(link->tag);
    if(public_view) {
        if(result==4) {
            unsigned count=link->tag==PP_OPEN ? link->data.open.count : 0;
            putchar(count);
            for(unsigned i=0;i<count;++i) put_input(link->data.open.hints[i]);
        }
        return;
    }
    put_identity(link->tag==PP_OPEN ? link->data.open.identity :
        link->tag==PP_QUARANTINED ? link->data.quarantined : empty);
    if(link->tag==PP_OPEN) {
        put_word(link->data.open.floor.ms); put_word(link->data.open.rate_time.ms); put_word(link->data.open.credits);
        putchar(link->data.open.sequence.tag);
        put_wide(link->data.open.sequence.tag==PP_SEQUENCED ? link->data.open.sequence.data.last : 0);
        putchar(link->data.open.count);
        for(unsigned i=0;i<PP_HINTS;++i) put_input(i<link->data.open.count ? link->data.open.hints[i] : nothing);
    } else {
        for(unsigned i=0;i<118;++i) putchar(0);
    }
}
int main(int argc, char **argv) {
    public_view=argc==2 && !strcmp(argv[1],"--public");
    struct pp_link link={0}; int command;
    while((command=getchar())!=EOF) {
        fail=byte(); calls=0;
        struct pp_event event={0}; pp_u8 *bytes=NULL;
        switch(command) {
        case 0: event.kind=PP_RESET; break;
        case 1: event.kind=PP_INTRODUCE; event.data.introduce.identity=identity();
            event.data.introduce.floor.ms=word(); event.data.introduce.now.ms=word(); break;
        case 2: event.kind=PP_RECEIVE; event.data.receive.now.ms=word();
            event.data.receive.size=word(); assert(event.data.receive.size<=4096);
            bytes=malloc(event.data.receive.size+1); assert(bytes);
            read_bytes(bytes,event.data.receive.size); event.data.receive.bytes=bytes; break;
        case 3: event.kind=PP_CONFIRM; event.data.confirm=input(); break;
        case 4: event.kind=PP_ADVANCE; event.data.advance.floor.ms=word(); event.data.advance.now.ms=word(); break;
        case 5: {
            struct pp_time floor={word()},now={word()}; struct pp_input view[PP_HINTS];
            unsigned count=pp_frame(&link,floor,now,view);
            assert(count==(link.tag==PP_OPEN ? link.data.open.count : 0));
            for(unsigned i=0;i<count;++i) assert(!memcmp(&view[i],&link.data.open.hints[i],sizeof(view[i])));
            snapshot(&link,4); continue;
        }
        case 6: case 7: {
            struct pp_identity id=identity(); pp_u64 seq=wide(); pp_u8 out[PP_WIRE_SIZE]={0}; int ok;
            if(command==6) { struct pp_input in=input(); ok=pp_encode(&id,seq,&in,out); }
            else ok=pp_encode_probe(&id,seq,out);
            putchar(ok); putchar(calls); if(!ok) memset(out,0,sizeof(out));
            fwrite(out,1,sizeof(out),stdout); continue;
        }
        default: abort();
        }
        int result=pp_transition(&link,&event); free(bytes); snapshot(&link,result);
    }
    assert(!ferror(stdin)); return ferror(stdout) ? 1 : 0;
}
