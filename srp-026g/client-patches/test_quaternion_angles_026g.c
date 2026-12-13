/* Patch 299's sines and cosines (quaternion_angles_026g.asm's
 * quaternion_angles_values) against this CPU's x87, natively, every float.
 *
 *   nasm -f elf32 quaternion_angles_026g.asm -o q.o
 *   gcc -m32 -O2 -msse2 -ffreestanding -fno-stack-protector -nostdlib -static -fno-pie -no-pie \
 *       test_quaternion_angles_026g.c q.o -o t && ./t
 *
 * Freestanding (Linux system calls, no 32-bit libc needed). For every float x
 * (bits 0 to 2^32 - 1, by STEP: 1 unless -DSTEP=n, all of them) as the x half
 * (the y and z halves other floats), each value the function gives (its
 * refused mask's bit clear) must be the float the x87's fsin or fcos of the
 * half rounds to (fld dword / fsin / fstp dword: the game's vostok::math::sin
 * and cos and their caller's store); a refused one is the game's own function
 * in the game. The x87 runs with Linux's control word (64-bit precision, round
 * to nearest), as patch 136's crate test does. Prints the counts (hexadecimal); exit code 1
 * on any difference. */
typedef unsigned int u32;
typedef unsigned long long u64;
#ifndef STEP
#define STEP 1
#endif

extern u32 quaternion_angles_values(const float *halves, float *values);

/* the hook's own references, never reached here */
void engine_sin(void) { __builtin_trap(); }
void engine_cos(void) { __builtin_trap(); }

static float x87(float x, int cosine)
{
    float out;
    if (cosine)
        __asm__ volatile("flds %1\n\tfcos\n\tfstps %0" : "=m"(out) : "m"(x) : "st");
    else
        __asm__ volatile("flds %1\n\tfsin\n\tfstps %0" : "=m"(out) : "m"(x) : "st");
    return out;
}

static u32 bits(float f) { union { float f; u32 u; } v = { .f = f }; return v.u; }
static float from(u32 u) { union { u32 u; float f; } v = { .u = u }; return v.f; }

static void out(const char *s, u32 n) { u32 r = 4; __asm__ volatile("int $0x80" : "+a"(r) : "b"(1), "c"(s), "d"(n) : "memory"); }

static void hex(u32 n) { char t[9]; for (int i = 0; i < 8; ++i) t[i] = "0123456789abcdef"[(n >> (28 - 4 * i)) & 15]; t[8] = ' '; out(t, 9); }

/* a count, in hexadecimal (no 64-bit division without libgcc) */
static void number(const char *label, u64 n)
{
    u32 l = 0; while (label[l]) ++l;
    out(label, l); out(" 0x", 3); hex((u32)(n >> 32)); hex((u32)n);
}


void _start(void)
{
    u64 step = STEP;
    u64 asked = 0, refused = 0, differ = 0;
    for (u64 b = 0; b <= 0xFFFFFFFFull; b += step) {
        float halves[3], values[6];
        halves[0] = from((u32)b);
        halves[1] = from((u32)(b * 2654435761u));
        halves[2] = from((u32)(b ^ 0x5A5A5A5Au));
        u32 mask = quaternion_angles_values(halves, values);
        for (int i = 0; i < 6; ++i) {
            ++asked;
            if (mask & (1u << i)) { ++refused; continue; }
            float want = x87(halves[i / 2], i & 1);
            if (bits(values[i]) != bits(want) && differ++ < 10) {
                out(i & 1 ? "cos " : "sin ", 4); hex(bits(halves[i / 2])); hex(bits(values[i])); hex(bits(want)); out("\n", 1);
            }
        }
    }
    number("values", asked); number("refused", refused); number("differ", differ); out("\n", 1);
    __asm__ volatile("int $0x80" :: "a"(1), "b"(differ != 0));
    __builtin_unreachable();
}
