/* Patch 238: renderer::sort_models (0x13C160) in the same order, without its
 * entries' reference counts and with each entry's keys read once (README
 * "The render list's sort, the same order").
 *
 * The game builds a sort_surfaces_predicate_entry per surface (0x13BFA0: its
 * pixel shader held by an intrusive pointer, the vertex and pixel hardware
 * shaders, the instance's factor and two bytes of its material effects) and
 * sorts them with STLport's std::sort (0x146E50 then 0x146FA0); every copy
 * of an entry, in the partition, the pivot, the insertion and the heap,
 * raises and lowers the shader's count, and every tie on the pixel shader
 * compares the two shaders' texture lists item by item (0x3D8960). Here an
 * entry is plain values read once: the predicate's keys (0x13C090) as a
 * 64-bit number, the pixel shader's key and texture list, and the factor; the
 * sort is the same STLport algorithm step for step (the
 * same median of three, partition, depth limit, heap sort and insertion
 * sorts, each comparison the predicate's answer), so equal surfaces come out
 * in the original's order too. The counts are never touched: each shader is
 * held by its pass throughout, so the original's raises and lowers came back
 * to where they started and never released one. */
#pragma GCC optimize("O2")

typedef unsigned char u8;
typedef unsigned int u32;
typedef unsigned long long u64;

#include "engine_026g.h"

/* the r_ options the predicate reads, and use_one_material */
#define SORT_BY_DISTANCE 0x1F1D97B      /* r_sort_by_distance: the factor alone */
#define SORT_KEYS 0x1F1D97C             /* r_sort0: the material's kind and rank, then the vertex shader */
#define SORT_BAND 0x1F1D97E             /* r_sort2: factors under 3 apart, in their own order */
#define USE_ONE_MATERIAL 0x1F1D991      /* the default material effects of the vertex input, not the instance's */
#define DEFAULT_EFFECTS 0x1E1B7BC       /* those defaults, by vertex_input_type_index */
#define BAND 3.0f                       /* the predicate's 0xA2D73C */
#define THRESHOLD 16                    /* STLport's __stl_threshold */

/* One surface, its keys in the predicate's order: material (with r_sort0:
 * the kind ascending, the rank descending, the vertex shader ascending; 0
 * without), then the pixel shader, then its texture list (compared item by
 * item only when the shaders tie), then the factor. */
struct entry {
    u64 material;
    u32 shader;         /* the pixel shader's key */
    u32 textures;       /* its res_texture_list */
    float factor;       /* the instance's +5Ch */
    u32 instance;       /* the render_surface_instance */
};
_Static_assert(sizeof(struct entry) == 24, "sort_surfaces_026g.asm's ROOM");

enum order_kind { BY_FACTOR, BY_MATERIAL };

struct order {
    enum order_kind kind;
    union {
        struct { u8 keys, band; } material;   /* r_sort0, r_sort2 */
    };
};

static u32 at(u32 address) { return *(const u32 *)address; }
static u8 byte_at(u32 address) { return *(const u8 *)address; }

static struct order order_now(void)
{
    struct order order;
    if (byte_at(SORT_BY_DISTANCE)) {
        order.kind = BY_FACTOR;
    } else {
        order.kind = BY_MATERIAL;
        order.material.keys = byte_at(SORT_KEYS) != 0;
        order.material.band = byte_at(SORT_BAND) != 0;
    }
    return order;
}

/* the entry's constructor, 0x13BFA0 */
static struct entry entry_of(u32 instance, u32 stage, int by_lod, int one_material, int keys)
{
    u32 surface = at(instance + 0x38);
    u32 owner = at(surface + 0x1C);
    u32 effects = owner && !one_material
        ? (u32)engine_material_effects(owner, at(surface + 0x48))
        : at(DEFAULT_EFFECTS + 4 * engine_vertex_input_type_index(at(surface + 0x48)));
    u32 lod = by_lod ? engine_shader_lod_index(instance) : 0;
    u32 effect = at(effects + 0x28 + 4 * stage);
    u32 pass = at(at(at(at(effect + 0x5624) + 4 * lod) + 8));
    u32 shader = at(pass + 0x10);
    struct entry e;
    e.material = keys ? (u64)byte_at(effects + 4) << 40 | (u64)(255 - byte_at(effects + 0xD)) << 32
                            | at(at(at(pass + 8) + 4) + 8)
                      : 0;
    e.shader = at(at(shader + 4) + 8);
    e.textures = at(shader + 0xC);
    e.factor = *(const float *)(instance + 0x5C);
    e.instance = instance;
    return e;
}

/* res_texture_list::compare (0x3D8960) as the predicate asks it: left's and
 * right's lists item by item, then by length */
static int textures_compare(u32 l, u32 r)
{
    u32 lb = at(l + 4), rb = at(r + 4);
    u32 ln = (u32)((int)(at(l + 8) - lb) >> 2), rn = (u32)((int)(at(r + 8) - rb) >> 2);
    u32 n = ln < rn ? ln : rn;
    for (u32 i = 0; i < n; i++) {
        u32 a = at(lb + 4 * i), b = at(rb + 4 * i);
        if (a < b) return -1;
        if (a > b) return 1;
    }
    if (ln < rn) return -1;
    return rn < ln;
}

/* the predicate, 0x13C090: left before right */
static int less(const struct order *o, const struct entry *l, const struct entry *r)
{
    if (o->kind == BY_FACTOR)
        return r->factor > l->factor;
    if (o->material.band) {
        float lf = l->factor, rf = r->factor;
        if (lf <= BAND && rf > BAND) return 1;
        if (lf >= BAND && BAND > rf) return 0;
        if (BAND > lf && BAND > rf) return rf > lf;
    }
    if (l->material != r->material) return l->material < r->material;
    if (l->shader != r->shader) return l->shader < r->shader;
    if (l->textures != r->textures) {
        int c = textures_compare(l->textures, r->textures);
        if (c) return c < 0;
    }
    return r->factor > l->factor;
}

/* STLport's std::sort, each step as the game's instantiation takes it */

static const struct entry *median(const struct order *o, const struct entry *a, const struct entry *b,
                                  const struct entry *c)
{
    if (less(o, a, b)) {
        if (less(o, b, c)) return b;
        if (less(o, a, c)) return c;
        return a;
    }
    if (less(o, a, c)) return a;
    if (less(o, b, c)) return c;
    return b;
}

static struct entry *partition(const struct order *o, struct entry *first, struct entry *last, struct entry pivot)
{
    for (;;) {
        while (less(o, first, &pivot)) ++first;
        --last;
        while (less(o, &pivot, last)) --last;
        if (!(first < last)) return first;
        struct entry t = *first;
        *first = *last;
        *last = t;
        ++first;
    }
}

static void push_heap(const struct order *o, struct entry *first, int hole, int top, struct entry value)
{
    int parent = (hole - 1) / 2;
    while (hole > top && less(o, first + parent, &value)) {
        first[hole] = first[parent];
        hole = parent;
        parent = (hole - 1) / 2;
    }
    first[hole] = value;
}

static void adjust_heap(const struct order *o, struct entry *first, int hole, int len, struct entry value)
{
    int top = hole, child = 2 * hole + 2;
    while (child < len) {
        if (less(o, first + child, first + (child - 1))) child--;
        first[hole] = first[child];
        hole = child;
        child = 2 * (child + 1);
    }
    if (child == len) {
        first[hole] = first[child - 1];
        hole = child - 1;
    }
    push_heap(o, first, hole, top, value);
}

/* partial_sort(first, last, last): make_heap, then sort_heap */
void sort_surfaces_heap(const struct order *o, struct entry *first, struct entry *last)
{
    int len = last - first;
    if (len >= 2) {
        for (int parent = (len - 2) / 2;; parent--) {
            adjust_heap(o, first, parent, len, first[parent]);
            if (parent == 0) break;
        }
    }
    while (last - first > 1) {
        --last;
        struct entry value = *last;
        *last = *first;
        adjust_heap(o, first, 0, last - first, value);
    }
}

static void introsort(const struct order *o, struct entry *first, struct entry *last, int depth)
{
    while (last - first > THRESHOLD) {
        if (depth == 0) {
            sort_surfaces_heap(o, first, last);
            return;
        }
        --depth;
        struct entry *cut = partition(o, first, last, *median(o, first, first + (last - first) / 2, last - 1));
        introsort(o, cut, last, depth);
        last = cut;
    }
}

static void unguarded_linear_insert(const struct order *o, struct entry *last, struct entry value)
{
    struct entry *next = last - 1;
    while (less(o, &value, next)) {
        *last = *next;
        last = next;
        --next;
    }
    *last = value;
}

static void insertion_sort(const struct order *o, struct entry *first, struct entry *last)
{
    if (first == last) return;
    for (struct entry *i = first + 1; i != last; ++i) {
        struct entry value = *i;
        if (less(o, &value, first)) {
            for (struct entry *p = i; p != first; --p) *p = p[-1];
            *first = value;
        } else {
            unguarded_linear_insert(o, i, value);
        }
    }
}

void sort_surfaces_entries(const struct order *o, struct entry *first, struct entry *last)
{
    int n = last - first, lg = 0;
    if (!n) return;
    while (n != 1) {
        n >>= 1;
        lg++;
    }
    introsort(o, first, last, 2 * lg);
    if (last - first > THRESHOLD) {
        insertion_sort(o, first, first + THRESHOLD);
        for (struct entry *i = first + THRESHOLD; i != last; ++i) unguarded_linear_insert(o, i, *i);
    } else {
        insertion_sort(o, first, last);
    }
}

/* sort_models(instances, stage, by_lod) with `room` of an entry per instance
 * (sort_surfaces_026g.asm takes it off the stack as the original takes its
 * entries): the instances in the order the original leaves them */
void sort_surfaces(u32 *instances, u32 stage, u32 by_lod, struct entry *room)
{
    u32 *begin = (u32 *)instances[0], *end = (u32 *)instances[1];
    int n = end - begin;
    if (!n) return;
    struct order order = order_now();
    int one_material = byte_at(USE_ONE_MATERIAL) != 0;
    int keys = order.kind == BY_MATERIAL && order.material.keys;
    for (int i = 0; i < n; i++) room[i] = entry_of(begin[i], stage, by_lod != 0, one_material, keys);
    sort_surfaces_entries(&order, room, room + n);
    for (int i = 0; i < n; i++) begin[i] = room[i].instance;
}
