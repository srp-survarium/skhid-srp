/* Run vertex programs in pairs through D3D11 and compare everything they write, bit for bit.
 *
 *     skinned_vertex.exe <list>      the list: lines of "<old blob> <new blob>" (game blobs: include
 *                                    records, then the DXBC)
 *
 * Each pair gets the same vertices and constants; every output of the vertex program (its whole
 * output signature) is captured with stream output, no rasterizer. The vertices cover bone indices
 * at both ends of the 80-entry tables and between, weights that sum to 1 and weights that do not,
 * and vertices with and without weapon-decal-uv's tag. */
#define COBJMACROS
#include <d3d11.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define OK(call) do { HRESULT hr = (call); if (FAILED(hr)) { \
    fprintf(stderr, "%s failed (%lx)\n", #call, (long)hr); exit(1); } } while (0)

enum { VERTICES = 4096, BONES = 80, ELEMENTS = 32, BUFFERS = 8, BUFFER_FLOATS = 4 * 4096, UINT_TYPE = 1, FLOAT_TYPE = 3 };

typedef struct { const char *name; UINT index, type, components; } Element;
typedef struct { BYTE *code; size_t size; Element inputs[ELEMENTS], outputs[ELEMENTS]; UINT input_count, output_count; } Program;

static ID3D11Device *device;
static ID3D11DeviceContext *ctx;
static uint32_t seed = 0x9e3779b9;

static uint32_t random32(void) {
    seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
    return seed;
}

/* A float in [low, high), of 24 random bits. */
static float random_float(float low, float high) {
    return low + (high - low) * (float)(random32() >> 8) / 16777216.0f;
}

static UINT word(const BYTE *at) { UINT value; memcpy(&value, at, 4); return value; }

static const BYTE *chunk(const Program *p, const char *tag) {
    for (UINT i = 0; i < word(p->code + 28); ++i) {
        const BYTE *at = p->code + word(p->code + 32 + 4 * i);
        if (!memcmp(at, tag, 4)) return at + 8;
    }
    fprintf(stderr, "no %s chunk\n", tag);
    exit(1);
}

static UINT signature(const Program *p, const char *tag, Element *elements) {
    const BYTE *data = chunk(p, tag);
    UINT count = word(data);
    if (count > ELEMENTS) exit(1);
    for (UINT i = 0; i < count; ++i) {
        const BYTE *e = data + 8 + 24 * i;
        UINT mask = e[20], components = 0;
        for (; mask; mask >>= 1) components += mask & 1;
        elements[i] = (Element){(const char *)data + word(e), word(e + 4), word(e + 12), components};
    }
    return count;
}

static Program load(const char *path) {
    Program p = {0};
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); exit(1); }
    static BYTE file[256 * 1024];
    size_t n = fread(file, 1, sizeof(file), f);
    fclose(f);
    size_t header = n >= 4 ? 4 + 264ull * word(file) : n;
    if (n == sizeof(file) || header + 32 > n || memcmp(file + header, "DXBC", 4)) {
        fprintf(stderr, "%s is not a game shader blob\n", path);
        exit(1);
    }
    p.size = n - header;
    p.code = malloc(p.size);
    memcpy(p.code, file + header, p.size);
    p.input_count = signature(&p, "ISGN", p.inputs);
    p.output_count = signature(&p, "OSGN", p.outputs);
    return p;
}

static ID3D11Buffer *buffer(UINT size, UINT bind, D3D11_USAGE usage, const void *data) {
    D3D11_BUFFER_DESC desc = {.ByteWidth = size, .Usage = usage, .BindFlags = bind,
                              .CPUAccessFlags = usage == D3D11_USAGE_STAGING ? D3D11_CPU_ACCESS_READ : 0};
    D3D11_SUBRESOURCE_DATA initial = {.pSysMem = data};
    ID3D11Buffer *made;
    OK(ID3D11Device_CreateBuffer(device, &desc, data ? &initial : NULL, &made));
    return made;
}

/* Every input element is four 32-bit values. A vertex's bones go by its number modulo 8, its weights
 * by the next two bits: every kind of one meets every kind of the other. */
static void fill_vertices(const Program *p, uint32_t *data) {
    static const float whole[][4] = {{1, 0, 0, 0}, {0, 0, 0, 0}, {.25f, .25f, .25f, 0}, {.5f, .5f, 0, 0}};
    for (UINT v = 0; v < VERTICES; ++v) for (UINT e = 0; e < p->input_count; ++e) {
        const Element *in = &p->inputs[e];
        uint32_t *at = data + 4 * (v * p->input_count + e);
        float values[4];
        if (in->type == UINT_TYPE) {
            /* The tables' ends, alone and mixed, then any bone. */
            for (UINT c = 0, kind = v % 8; c < 4; ++c) {
                at[c] = kind == 0 ? 0 : kind == 1 ? BONES - 1 : kind == 2 ? (c & 1 ? BONES - 1 : 0)
                      : kind == 3 ? (c & 1 ? 0 : BONES - 1) : random32() % BONES;
            }
            continue;
        }
        if (!strcmp(in->name, "BLENDWEIGHT")) {
            UINT kind = v / 8 % 4;
            if (kind == 0) {            /* one bone, the last bone, even shares */
                memcpy(values, whole[v / 32 % 4], sizeof(values));
            } else if (kind == 3) {     /* any weights: their sum is not 1, some are negative */
                for (int c = 0; c < 4; ++c) values[c] = random_float(-2, 2);
            } else {                    /* shares of one whole, the last bone's left over */
                float sum = 0;
                for (int c = 0; c < 4; ++c) sum += values[c] = random_float(0.01f, 1);
                for (int c = 0; c < 4; ++c) values[c] /= sum;
            }
        } else if (!strcmp(in->name, "POSITION")) {
            for (int c = 0; c < 4; ++c) values[c] = random_float(-2, 2);
        } else if (!strcmp(in->name, "TEXCOORD")) {
            for (int c = 0; c < 4; ++c) values[c] = random_float(-4, 4);
        } else {
            /* The tangent frame's bytes; every third vertex carries weapon-decal-uv's tag in the
             * normal's and the binormal's fourth ('S', 'D'). */
            for (int c = 0; c < 4; ++c) values[c] = (float)(random32() % 256) / 255.0f;
            if (v % 3 == 0 && !strcmp(in->name, "NORMAL")) values[3] = 'S' / 255.0f;
            if (v % 3 == 0 && !strcmp(in->name, "BINORMAL")) values[3] = 'D' / 255.0f;
        }
        memcpy(at, values, sizeof(values));
    }
}

/* What the program writes for the bound vertices: `stride` bytes a vertex. */
static BYTE *run(const Program *p, const D3D11_INPUT_ELEMENT_DESC *layout, UINT *stride) {
    D3D11_SO_DECLARATION_ENTRY entries[ELEMENTS];
    *stride = 0;
    for (UINT i = 0; i < p->output_count; ++i) {
        entries[i] = (D3D11_SO_DECLARATION_ENTRY){0, p->outputs[i].name, p->outputs[i].index, 0, p->outputs[i].components, 0};
        *stride += 4 * p->outputs[i].components;
    }
    ID3D11VertexShader *vs;
    ID3D11GeometryShader *capture;
    ID3D11InputLayout *input;
    OK(ID3D11Device_CreateVertexShader(device, p->code, p->size, NULL, &vs));
    OK(ID3D11Device_CreateGeometryShaderWithStreamOutput(device, p->code, p->size, entries, p->output_count,
                                                        stride, 1, D3D11_SO_NO_RASTERIZED_STREAM, NULL, &capture));
    OK(ID3D11Device_CreateInputLayout(device, layout, p->input_count, p->code, p->size, &input));
    ID3D11Buffer *target = buffer(*stride * VERTICES, D3D11_BIND_STREAM_OUTPUT, D3D11_USAGE_DEFAULT, NULL);
    ID3D11Buffer *staging = buffer(*stride * VERTICES, 0, D3D11_USAGE_STAGING, NULL);
    D3D11_QUERY_DESC query_desc = {D3D11_QUERY_SO_STATISTICS, 0};
    ID3D11Query *query;
    OK(ID3D11Device_CreateQuery(device, &query_desc, &query));
    UINT offset = 0;
    ID3D11DeviceContext_IASetInputLayout(ctx, input);
    ID3D11DeviceContext_VSSetShader(ctx, vs, NULL, 0);
    ID3D11DeviceContext_GSSetShader(ctx, capture, NULL, 0);
    ID3D11DeviceContext_SOSetTargets(ctx, 1, &target, &offset);
    ID3D11DeviceContext_Begin(ctx, (ID3D11Asynchronous *)query);
    ID3D11DeviceContext_Draw(ctx, VERTICES, 0);
    ID3D11DeviceContext_End(ctx, (ID3D11Asynchronous *)query);
    ID3D11DeviceContext_SOSetTargets(ctx, 0, NULL, NULL);
    D3D11_QUERY_DATA_SO_STATISTICS written;
    while (ID3D11DeviceContext_GetData(ctx, (ID3D11Asynchronous *)query, &written, sizeof(written), 0) != S_OK) Sleep(1);
    if (written.NumPrimitivesWritten != VERTICES) {
        fprintf(stderr, "%lu of %d vertices captured\n", (unsigned long)written.NumPrimitivesWritten, VERTICES);
        exit(1);
    }
    ID3D11DeviceContext_CopyResource(ctx, (ID3D11Resource *)staging, (ID3D11Resource *)target);
    D3D11_MAPPED_SUBRESOURCE map;
    OK(ID3D11DeviceContext_Map(ctx, (ID3D11Resource *)staging, 0, D3D11_MAP_READ, 0, &map));
    BYTE *result = malloc(*stride * VERTICES);
    memcpy(result, map.pData, *stride * VERTICES);
    ID3D11DeviceContext_Unmap(ctx, (ID3D11Resource *)staging, 0);
    ID3D11Query_Release(query);
    ID3D11Buffer_Release(staging);
    ID3D11Buffer_Release(target);
    ID3D11InputLayout_Release(input);
    ID3D11GeometryShader_Release(capture);
    ID3D11VertexShader_Release(vs);
    return result;
}

static UINT compare(const char *old_path, const char *new_path) {
    Program old = load(old_path), new = load(new_path);
    if (old.input_count != new.input_count || old.output_count != new.output_count) {
        fprintf(stderr, "%s: another signature\n", new_path);
        exit(1);
    }
    D3D11_INPUT_ELEMENT_DESC layout[ELEMENTS];
    for (UINT i = 0; i < old.input_count; ++i) {
        const Element *a = &old.inputs[i], *b = &new.inputs[i];
        if (strcmp(a->name, b->name) || a->index != b->index || a->type != b->type
            || (a->type != UINT_TYPE && a->type != FLOAT_TYPE)) {
            fprintf(stderr, "%s: another input signature\n", new_path);
            exit(1);
        }
        layout[i] = (D3D11_INPUT_ELEMENT_DESC){a->name, a->index,
            a->type == UINT_TYPE ? DXGI_FORMAT_R32G32B32A32_UINT : DXGI_FORMAT_R32G32B32A32_FLOAT,
            0, 16 * i, D3D11_INPUT_PER_VERTEX_DATA, 0};
    }
    UINT vertex_size = 16 * old.input_count, offset = 0, old_stride, new_stride;
    uint32_t *data = malloc(vertex_size * VERTICES);
    fill_vertices(&old, data);
    ID3D11Buffer *vertices = buffer(vertex_size * VERTICES, D3D11_BIND_VERTEX_BUFFER, D3D11_USAGE_DEFAULT, data);
    ID3D11DeviceContext_IASetVertexBuffers(ctx, 0, 1, &vertices, &vertex_size, &offset);
    BYTE *a = run(&old, layout, &old_stride), *b = run(&new, layout, &new_stride);
    if (old_stride != new_stride) {
        fprintf(stderr, "%s: another output signature\n", new_path);
        exit(1);
    }
    /* The capture is of the program: vertices differ, and the texture coordinates are not constant. */
    if (!memcmp(a, a + old_stride, old_stride) || !memcmp(a, a + 5 * old_stride, old_stride)) {
        fprintf(stderr, "%s: the capture does not follow the vertices\n", old_path);
        exit(1);
    }
    for (UINT i = 0; i < old_stride * VERTICES; i += 4) {
        if (memcmp(a + i, b + i, 4)) {
            fprintf(stderr, "%s: vertex %u, output float %u: %08x, was %08x\n", new_path, i / old_stride,
                    i % old_stride / 4, word(b + i), word(a + i));
            exit(1);
        }
    }
    free(a); free(b); free(data);
    free(old.code); free(new.code);
    ID3D11Buffer_Release(vertices);
    return old_stride / 4;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    OK(D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION, &device, NULL, &ctx));
    /* Every constant buffer slot the programs declare: bones, transforms, the bake's matrices. */
    ID3D11Buffer *constants[BUFFERS];
    static float values[BUFFER_FLOATS];
    for (int slot = 0; slot < BUFFERS; ++slot) {
        for (int i = 0; i < BUFFER_FLOATS; ++i) values[i] = random_float(-1, 1);
        constants[slot] = buffer(sizeof(values), D3D11_BIND_CONSTANT_BUFFER, D3D11_USAGE_DEFAULT, values);
    }
    ID3D11DeviceContext_VSSetConstantBuffers(ctx, 0, BUFFERS, constants);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_POINTLIST);
    FILE *list = fopen(argv[1], "r");
    if (!list) { perror(argv[1]); return 1; }
    static char old_path[1024], new_path[1024];
    UINT pairs = 0, floats = 0;
    while (fscanf(list, "%1023s %1023s", old_path, new_path) == 2) {
        floats += compare(old_path, new_path) * VERTICES;
        ++pairs;
    }
    if (!pairs) return 1;
    printf("%u pairs of programs write the same %u floats, bit for bit (%d vertices each)\n", pairs, floats, VERTICES);
    return 0;
}
