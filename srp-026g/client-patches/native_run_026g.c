/* Calls one function of a 0.26g exe on many inputs, on this machine's CPU (native_run_026g.py builds and runs it):
 *
 *     native_run <exe> <job> <out>
 *
 * A freestanding 32-bit Linux program, linked above the game's addresses. It maps the exe's sections where the game
 * has them, and the job's data; each case's frame is copied to its place, the function is called with the engine
 * threads' x87 and SSE modes, and the frame and the registers after the call are written out. With `repeats`, it
 * writes instead the cycles of the fastest of that many passes over all cases. */
typedef unsigned int u32;
typedef unsigned char u8;

struct job {
    u32 entry, ecx, args[8], argc, mxcsr, fpcw;
    u32 data, data_size;   /* mapped once; its bytes follow this header */
    u32 frame, frame_size; /* inside the data: the bytes of each case, after the data's */
    u32 count, repeats;
    u32 fresh;             /* each case in a process of its own: what one leaves in the exe's data the next never sees */
};
/* what a call left: EAX, EBX, ESI, EDI, EBP, the arguments' bytes it popped, the x87's control word, top and tags,
 * the MXCSR's modes */
struct left { u32 eax, ebx, esi, edi, ebp, popped, x87, tags, mxcsr; };

enum { IMAGE_BASE = 0x10000, STACK = 0x58000000, STACK_SIZE = 0x100000, GARBAGE = 0x8000 };

static int sys(int n, u32 a, u32 b, u32 c, u32 d, u32 e, u32 f) {
    int r;
    u32 six[7] = {(u32)n, a, b, c, d, e, f};
    __asm__ volatile("push %%ebx; push %%ebp; push %%esi; push %%edi; mov (%%eax),%%edx; mov 4(%%eax),%%ebx;"
                     "mov 8(%%eax),%%ecx; mov 16(%%eax),%%esi; mov 20(%%eax),%%edi; mov 24(%%eax),%%ebp;"
                     "push 12(%%eax); mov %%edx,%%eax; pop %%edx; int $0x80; pop %%edi; pop %%esi; pop %%ebp; pop %%ebx"
                     : "=a"(r) : "a"(six) : "ecx", "edx", "memory", "cc");
    return r;
}
static void quit(const char *why) {
    u32 n = 0;
    while (why[n]) n++;
    sys(4, 2, (u32)why, n, 0, 0, 0);
    sys(1, 1, 0, 0, 0, 0, 0);
}
static void copy(void *to, const void *from, u32 n) {
    __asm__ volatile("rep movsb" : "+D"(to), "+S"(from), "+c"(n) :: "memory");
}
static void *map(u32 at, u32 size) {
    int got = sys(192, at, size, 7, 0x32 | (at ? 0x100000 : 0), -1, 0); /* private, anonymous, at that place */
    if ((u32)got > 0xFFFFF000u || (at && (u32)got != at)) quit("native_run: no memory at a place the job names\n");
    return (void *)got;
}
/* a file whole in memory (private: written over freely) */
static u8 *file(const char *path, u32 *size) {
    static u8 stat[96];
    int fd = sys(5, (u32)path, 0, 0, 0, 0, 0);
    if (fd < 0 || sys(197, fd, (u32)stat, 0, 0, 0, 0) < 0) quit("native_run: cannot read a file\n");
    *size = *(u32 *)(stat + 44);
    int got = sys(192, 0, *size, 3, 2, fd, 0);
    if ((u32)got > 0xFFFFF000u) quit("native_run: cannot map a file\n");
    return (u8 *)got;
}

/* a crash in the exe's code: where, at which address, in which calls (by the frames' EBP); and what our own code says as it
   stops for a bug of its own, which it has put together to write it to a log there is none of here */
static char *hex(char *at, u32 value) {
    for (int shift = 28; shift >= 0; shift -= 4) *at++ = "0123456789ABCDEF"[value >> shift & 15];
    *at++ = ' ';
    return at;
}
u32 g_case;
__attribute__((force_align_arg_pointer)) static void crashed(int signal, u32 *info, u32 *context) {
    static char said[512];
    u32 *left = context + 5, ebp = left[6];  /* the mcontext: GS, FS, ES, DS, EDI, ESI, EBP, ESP, EBX, EDX, ECX, EAX */
    char *at = hex(hex(hex(hex(said, signal), g_case), left[14]), info[3]);
    for (int n = 4; n < 12; n++) at = hex(at, left[n]);
    for (int n = 0; n < 24 && ebp >= STACK && ebp < STACK + STACK_SIZE - 8; n++) {
        at = hex(at, ((u32 *)ebp)[1]);
        ebp = *(u32 *)ebp;
    }
    for (const char *p = (const char *)left[7]; p < (const char *)(STACK + STACK_SIZE - 32); p++) {
        const char *says = "a patch panicked", *q = p;
        while (*says && *says == *q) says++, q++;
        if (*says) continue;
        for (*at++ = '\n'; *p >= ' ' && at < said + sizeof said - 1;) *at++ = *p++;
        break;
    }
    *at = 0;
    quit(said);
}
static void watch(void) {
    u32 action[5] = {(u32)crashed, 4 | 0x40000000, 0, 0, 0};
    for (int n = 0; n < 5; n++) sys(174, (u32[]){4, 5, 7, 8, 11}[n], (u32)action, 0, 8, 0, 0);
}

u32 g_esp, g_entry, g_ecx, g_mxcsr, g_fpcw, h_esp, h_mxcsr, env[7];
struct left g_left;
void game_call(void);
void game_return(void);
__asm__(".text; game_call: push %ebp; push %ebx; push %esi; push %edi; stmxcsr h_mxcsr; mov %esp,h_esp;"
        "mov g_esp,%esp; fninit; fldcw g_fpcw; ldmxcsr g_mxcsr; mov g_ecx,%ecx;"
        "mov $0xB0B0B0B0,%ebx; mov $0x51515151,%esi; mov $0xD1D1D1D1,%edi; mov $0xEBEBEBEB,%ebp;"
        "mov $0xAAAA0001,%eax; mov $0xDDDD0003,%edx; jmp *g_entry;"
        "game_return: mov %eax,g_left; mov %ebx,g_left+4; mov %esi,g_left+8; mov %edi,g_left+12; mov %ebp,g_left+16;"
        "mov %esp,g_left+20; fnstenv env; stmxcsr g_left+32; mov h_esp,%esp; ldmxcsr h_mxcsr; fninit; cld;"
        "pop %edi; pop %esi; pop %ebx; pop %ebp; ret");

static u32 *stack_top;
static void call(const struct job *j) {
    u32 *sp = stack_top - 1 - j->argc;
    sp[0] = (u32)game_return;
    for (u32 i = 0; i < j->argc; i++) sp[1 + i] = j->args[i];
    g_esp = (u32)sp;
    game_call();
}
static unsigned long long now(void) {
    u32 lo, hi;
    __asm__ volatile("lfence; rdtsc" : "=a"(lo), "=d"(hi));
    return (unsigned long long)hi << 32 | lo;
}

/* 1 in the process that waited for another to do the case, 0 in that one; what stopped it stops both */
static int apart(void) {
    int child = sys(2, 0, 0, 0, 0, 0, 0), how = 0;
    if (!child) return 0;
    if (child < 0 || sys(7, child, (u32)&how, 0, 0, 0, 0) != child) quit("native_run: no process for a case\n");
    if (how & 0x7F) sys(37, sys(20, 0, 0, 0, 0, 0, 0), how & 0x7F, 0, 0, 0, 0);
    if (how) sys(1, how >> 8, 0, 0, 0, 0, 0);
    return 1;
}

static void work(const char *exe, const char *job, const char *own, const char *out) {
    u32 size;
    u8 *image = file(exe, &size), *pe = image + *(u32 *)(image + 60);
    u8 *section = pe + 24 + *(unsigned short *)(pe + 20);
    for (u32 i = 0; i < *(unsigned short *)(pe + 6); i++, section += 40) {
        u32 *s = (u32 *)(section + 8), size = s[0], rva = s[1], disk = s[2], raw = s[3];
        map(IMAGE_BASE + rva, ((size > disk ? size : disk) + 4095) & ~4095u);
        copy((void *)(IMAGE_BASE + rva), image + raw, size && size < disk ? size : disk);
    }
    u8 *bytes = file(job, &size);
    struct job j;
    copy(&j, bytes, sizeof j);
    if (size != sizeof j + j.data_size + j.count * j.frame_size) quit("native_run: the job's size is not its header's\n");
    map(j.data, (j.data_size + 4095) & ~4095u);
    copy((void *)j.data, bytes + sizeof j, j.data_size);
    const u8 *frames = bytes + sizeof j + j.data_size;
    stack_top = (u32 *)((u32)map(STACK, STACK_SIZE) + STACK_SIZE - 0x100);
    u8 *code = file(own, &size); /* the check's own code: its address, then the bytes; none: the address alone */
    if (size > 4) {
        map(*(u32 *)code & ~4095u, (size + 8191) & ~4095u);
        copy((void *)*(u32 *)code, code + 4, size - 4);
    }
    g_entry = j.entry, g_ecx = j.ecx, g_mxcsr = j.mxcsr, g_fpcw = j.fpcw;

    u32 total = j.repeats ? 8 : j.count * (j.frame_size + sizeof(struct left));
    int fd = sys(5, (u32)out, 01102, 0600, 0, 0, 0);
    if (fd < 0 || sys(93, fd, total, 0, 0, 0, 0) < 0) quit("native_run: cannot write the answers\n");
    int got = sys(192, 0, total, 3, 1, fd, 0);
    if ((u32)got > 0xFFFFF000u) quit("native_run: cannot map the answers\n");
    u8 *answer = (u8 *)got;

    if (j.repeats) {
        unsigned long long best = ~0ull;
        for (u32 pass = 0; pass < j.repeats; pass++) {
            unsigned long long spent = 0;
            for (u32 n = 0; n < j.count; n++) {
                copy((void *)j.frame, frames + n * j.frame_size, j.frame_size);
                unsigned long long from = now();
                call(&j);
                spent += now() - from;
            }
            if (spent < best) best = spent;
        }
        *(unsigned long long *)answer = best;
        return;
    }
    watch();
    for (u32 n = 0; n < j.count; n++) {
        g_case = n;
        if (j.fresh && apart()) {
            answer += j.frame_size + sizeof g_left;
            continue;
        }
        copy((void *)j.frame, frames + n * j.frame_size, j.frame_size);
        /* what earlier code left on the stack below, other bytes for each case */
        u32 word = 0x9E3779B9u * (n + 1);
        for (u32 *p = stack_top - GARBAGE / 4; p < stack_top; p++) *p = word = word * 1664525 + 1013904223;
        call(&j);
        g_left.popped -= (u32)(stack_top - j.argc);
        g_left.x87 = (env[0] & 0xFFFF) << 16 | (env[1] & 0x3800);
        g_left.tags = env[2] & 0xFFFF;
        g_left.mxcsr &= 0xFFC0;
        copy(answer, (void *)j.frame, j.frame_size);
        copy(answer + j.frame_size, &g_left, sizeof g_left);
        answer += j.frame_size + sizeof g_left;
        if (j.fresh) sys(1, 0, 0, 0, 0, 0, 0);
    }
}

__attribute__((used)) static void start(u32 *sp) {
    if (sp[0] != 5) quit("native_run <exe> <job> <own code> <out>\n");
    work((const char *)sp[2], (const char *)sp[3], (const char *)sp[4], (const char *)sp[5]);
    sys(1, 0, 0, 0, 0, 0, 0);
}
__asm__(".text; .globl _start; _start: mov %esp,%eax; and $-16,%esp; sub $12,%esp; push %eax; call start");
