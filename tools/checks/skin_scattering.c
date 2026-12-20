/* Draw with pixel programs in pairs through D3D11 and compare every pixel they write, bit for bit.
 *
 *     skin_scattering.exe <list>     the list: lines of "<vertex program> <old blob> <new blob>" (the
 *                                    vertex program a DXBC file whose outputs are the pixel programs'
 *                                    inputs; the blobs game blobs: include records, then the DXBC)
 *
 * Each pair draws the same frames: a quad over a 96 x 96 float target, its vertices' attributes, both
 * constant buffers and nine textures (with their mip levels) random, the same for both programs. The
 * frames vary what the skin's scattering branches on: the depth texture has bands where neighbouring
 * texels are within 0.01, within 5 and further apart; the view depth that scales the taps is far, near
 * and negative; the samplers are point and clamped, then trilinear and wrapped. */
#define COBJMACROS
#include <d3d11.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define OK(call) do { HRESULT hr = (call); if (FAILED(hr)) { \
    fprintf(stderr, "%s failed (%lx)\n", #call, (long)hr); exit(1); } } while (0)

enum { WIDTH = 96, HEIGHT = 96, FRAMES = 6, ATTRIBUTES = 16, TEXTURES = 9, TEXTURE_SIZE = 64, LEVELS = 7,
       SAMPLERS = 8, CONSTANTS = 64, ELEMENTS = 32, FLOAT_TYPE = 3, DEPTH_TEXTURE = 3, FIRST_LIGHTING = 4,
       LAST_LIGHTING = 5, SCREEN_RES = 14, SUN_COLOR = 24 };
#define SENTINEL 12345.0f

typedef struct { const char *name; UINT index, type, reg, mask; } Element;
typedef struct { BYTE *code; size_t size; Element inputs[ELEMENTS], outputs[ELEMENTS]; UINT input_count, output_count; } Program;
typedef struct {
    ID3D11Buffer *vertices, *constants[2];
    ID3D11ShaderResourceView *textures[TEXTURES];
    ID3D11SamplerState *samplers[SAMPLERS];
} Frame;

static ID3D11Device *device;
static ID3D11DeviceContext *ctx;
static ID3D11Texture2D *target, *staging;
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
        elements[i] = (Element){(const char *)data + word(e), word(e + 4), word(e + 12), word(e + 16), e[20]};
    }
    return count;
}

/* A DXBC file, or a game blob: its DXBC after the include records. */
static Program load(const char *path, int blob) {
    Program p = {0};
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); exit(1); }
    static BYTE file[256 * 1024];
    size_t n = fread(file, 1, sizeof(file), f);
    fclose(f);
    size_t header = !blob ? 0 : n >= 4 ? 4 + 264ull * word(file) : n;
    if (n == sizeof(file) || header + 32 > n || memcmp(file + header, "DXBC", 4)) {
        fprintf(stderr, "%s is not a shader\n", path);
        exit(1);
    }
    p.size = n - header;
    p.code = malloc(p.size);
    memcpy(p.code, file + header, p.size);
    p.input_count = signature(&p, "ISGN", p.inputs);
    p.output_count = signature(&p, "OSGN", p.outputs);
    return p;
}

static ID3D11Buffer *buffer(UINT size, UINT bind, const void *data) {
    D3D11_BUFFER_DESC desc = {.ByteWidth = size, .Usage = D3D11_USAGE_DEFAULT, .BindFlags = bind};
    D3D11_SUBRESOURCE_DATA initial = {.pSysMem = data};
    ID3D11Buffer *made;
    OK(ID3D11Device_CreateBuffer(device, &desc, &initial, &made));
    return made;
}

/* A texture of four floats a texel with all its mip levels, every level random. The depth texture's
 * first channel is 10 with a noise whose size goes by the row: 0.004 (every tap within 0.01 of its
 * neighbours), 0.5 (between the two limits) and 30 (beyond 5). The lighting is from -0.5 to 4. */
static ID3D11ShaderResourceView *texture(UINT slot) {
    static float texels[TEXTURE_SIZE * TEXTURE_SIZE * 4 * 2];
    static const float noise[] = {0.004f, 0.5f, 30.0f};
    D3D11_SUBRESOURCE_DATA levels[LEVELS];
    float *at = texels;
    for (UINT level = 0, size = TEXTURE_SIZE; level < LEVELS; ++level, size /= 2) {
        levels[level] = (D3D11_SUBRESOURCE_DATA){at, size * 16, 0};
        for (UINT y = 0; y < size; ++y) for (UINT x = 0; x < size; ++x, at += 4) {
            int lighting = slot >= FIRST_LIGHTING && slot <= LAST_LIGHTING;
            for (int c = 0; c < 4; ++c) at[c] = lighting ? random_float(-0.5f, 4) : random_float(0, 1);
            if (slot == DEPTH_TEXTURE) at[0] = 10 + noise[y * 6 / size % 3] * random_float(-1, 1);
        }
    }
    D3D11_TEXTURE2D_DESC desc = {TEXTURE_SIZE, TEXTURE_SIZE, LEVELS, 1, DXGI_FORMAT_R32G32B32A32_FLOAT, {1, 0},
                                 D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE, 0, 0};
    ID3D11Texture2D *made;
    ID3D11ShaderResourceView *view;
    OK(ID3D11Device_CreateTexture2D(device, &desc, levels, &made));
    OK(ID3D11Device_CreateShaderResourceView(device, (ID3D11Resource *)made, NULL, &view));
    ID3D11Texture2D_Release(made);
    return view;
}

/* A frame's inputs. The vertices: a position, then ATTRIBUTES values of four floats (a program takes
 * the first ones), in a range that goes by the frame: far, any sign, near. */
static Frame frame(UINT number) {
    static const float ranges[][2] = {{0.2f, 6}, {-4, 4}, {0.05f, 1.5f}};
    static const float corners[][2] = {{-1, -1}, {-1, 1}, {1, -1}, {1, 1}};
    Frame made;
    float vertices[4][1 + ATTRIBUTES][4], constants[CONSTANTS][4];
    for (int v = 0; v < 4; ++v) {
        memcpy(vertices[v][0], (float[]){corners[v][0], corners[v][1], 0.5f, 1}, sizeof(vertices[v][0]));
        for (int a = 1; a <= ATTRIBUTES; ++a) for (int c = 0; c < 4; ++c) {
            vertices[v][a][c] = random_float(ranges[number % 3][0], ranges[number % 3][1]);
        }
    }
    made.vertices = buffer(sizeof(vertices), D3D11_BIND_VERTEX_BUFFER, vertices);
    /* The program's own constants (the light's direction, the sun's, the eye ray's corner): away from 0,
     * either sign. The frame's: any, but the target's size and its inverse and the sun's colour. */
    for (int i = 0; i < CONSTANTS; ++i) for (int c = 0; c < 4; ++c) {
        constants[i][c] = random_float(0.25f, 1) * (random32() & 1 ? 1 : -1);
    }
    made.constants[0] = buffer(sizeof(constants), D3D11_BIND_CONSTANT_BUFFER, constants);
    for (int i = 0; i < CONSTANTS; ++i) for (int c = 0; c < 4; ++c) constants[i][c] = random_float(-1, 1);
    memcpy(constants[SCREEN_RES], (float[]){WIDTH, HEIGHT, 1.0f / WIDTH, 1.0f / HEIGHT}, sizeof(constants[0]));
    for (int c = 0; c < 4; ++c) constants[SUN_COLOR][c] = random_float(0, 2);
    made.constants[1] = buffer(sizeof(constants), D3D11_BIND_CONSTANT_BUFFER, constants);
    for (UINT slot = 0; slot < TEXTURES; ++slot) made.textures[slot] = texture(slot);
    D3D11_SAMPLER_DESC desc = {.Filter = number % 2 ? D3D11_FILTER_MIN_MAG_MIP_LINEAR : D3D11_FILTER_MIN_MAG_MIP_POINT,
                               .MaxAnisotropy = 1, .ComparisonFunc = D3D11_COMPARISON_NEVER, .MaxLOD = D3D11_FLOAT32_MAX};
    desc.AddressU = desc.AddressV = desc.AddressW = number % 2 ? D3D11_TEXTURE_ADDRESS_WRAP : D3D11_TEXTURE_ADDRESS_CLAMP;
    OK(ID3D11Device_CreateSamplerState(device, &desc, &made.samplers[0]));
    for (int slot = 1; slot < SAMPLERS; ++slot) made.samplers[slot] = made.samplers[0];
    return made;
}

/* The target after a draw with the program: WIDTH * HEIGHT pixels of four floats. */
static void draw(const Program *p, float *pixels) {
    static const float sentinel[] = {SENTINEL, SENTINEL, SENTINEL, SENTINEL};
    ID3D11PixelShader *shader;
    ID3D11RenderTargetView *view;
    OK(ID3D11Device_CreatePixelShader(device, p->code, p->size, NULL, &shader));
    OK(ID3D11Device_CreateRenderTargetView(device, (ID3D11Resource *)target, NULL, &view));
    ID3D11DeviceContext_OMSetRenderTargets(ctx, 1, &view, NULL);
    ID3D11DeviceContext_ClearRenderTargetView(ctx, view, sentinel);
    ID3D11DeviceContext_PSSetShader(ctx, shader, NULL, 0);
    ID3D11DeviceContext_Draw(ctx, 4, 0);
    ID3D11DeviceContext_CopyResource(ctx, (ID3D11Resource *)staging, (ID3D11Resource *)target);
    D3D11_MAPPED_SUBRESOURCE map;
    OK(ID3D11DeviceContext_Map(ctx, (ID3D11Resource *)staging, 0, D3D11_MAP_READ, 0, &map));
    for (UINT y = 0; y < HEIGHT; ++y) {
        memcpy(pixels + y * WIDTH * 4, (const BYTE *)map.pData + y * map.RowPitch, WIDTH * 16);
    }
    ID3D11DeviceContext_Unmap(ctx, (ID3D11Resource *)staging, 0);
    ID3D11RenderTargetView_Release(view);
    ID3D11PixelShader_Release(shader);
}

/* The vertex program writes what the pixel program reads: each input in the register and components
 * the vertex program gives that semantic. */
static void check_link(const Program *vs, const Program *ps, const char *path) {
    for (UINT i = 0; i < ps->input_count; ++i) {
        const Element *in = &ps->inputs[i];
        UINT o = 0;
        while (o < vs->output_count && (strcmp(vs->outputs[o].name, in->name) || vs->outputs[o].index != in->index)) ++o;
        if (o == vs->output_count || vs->outputs[o].reg != in->reg || (vs->outputs[o].mask & in->mask) != in->mask) {
            fprintf(stderr, "%s: the vertex program does not write %s%u as the pixel program reads it\n", path, in->name, in->index);
            exit(1);
        }
    }
}

/* The floats compared; pixels that are not finite numbers are counted in `odd`. */
static UINT compare(const char *vs_path, const char *old_path, const char *new_path, const Frame *frames, UINT *odd) {
    Program vs = load(vs_path, 0), old = load(old_path, 1), new = load(new_path, 1);
    check_link(&vs, &old, old_path);
    check_link(&vs, &new, new_path);
    D3D11_INPUT_ELEMENT_DESC layout[ELEMENTS];
    for (UINT i = 0; i < vs.input_count; ++i) {
        const Element *e = &vs.inputs[i];
        UINT place = strcmp(e->name, "POSITION") ? 1 + e->index : 0;
        if (e->type != FLOAT_TYPE || place > ATTRIBUTES) {
            fprintf(stderr, "%s: an input that is not one of the vertex's attributes\n", vs_path);
            exit(1);
        }
        layout[i] = (D3D11_INPUT_ELEMENT_DESC){e->name, e->index, DXGI_FORMAT_R32G32B32A32_FLOAT, 0, 16 * place,
                                               D3D11_INPUT_PER_VERTEX_DATA, 0};
    }
    ID3D11VertexShader *vertex;
    ID3D11InputLayout *input;
    OK(ID3D11Device_CreateVertexShader(device, vs.code, vs.size, NULL, &vertex));
    OK(ID3D11Device_CreateInputLayout(device, layout, vs.input_count, vs.code, vs.size, &input));
    ID3D11DeviceContext_IASetInputLayout(ctx, input);
    ID3D11DeviceContext_VSSetShader(ctx, vertex, NULL, 0);
    static float a[WIDTH * HEIGHT * 4], b[WIDTH * HEIGHT * 4];
    UINT varied = 0;
    for (UINT f = 0; f < FRAMES; ++f) {
        UINT stride = 16 * (1 + ATTRIBUTES), offset = 0;
        ID3D11DeviceContext_IASetVertexBuffers(ctx, 0, 1, &frames[f].vertices, &stride, &offset);
        ID3D11DeviceContext_PSSetConstantBuffers(ctx, 0, 2, frames[f].constants);
        ID3D11DeviceContext_PSSetShaderResources(ctx, 0, TEXTURES, frames[f].textures);
        ID3D11DeviceContext_PSSetSamplers(ctx, 0, SAMPLERS, frames[f].samplers);
        draw(&old, a);
        draw(&new, b);
        for (UINT i = 0; i < WIDTH * HEIGHT * 4; ++i) {
            if (memcmp(a + i, b + i, 4)) {
                fprintf(stderr, "%s: frame %u, pixel %u, %u, float %u: %08x, was %08x\n", new_path, f, i / 4 % WIDTH,
                        i / 4 / WIDTH, i % 4, word((BYTE *)(b + i)), word((BYTE *)(a + i)));
                exit(1);
            }
        }
        /* The capture is of the program: every pixel was written, and neighbours differ. */
        for (UINT i = 0; i < WIDTH * HEIGHT; ++i) {
            const float *pixel = a + 4 * i;
            if (pixel[0] == SENTINEL && pixel[1] == SENTINEL && pixel[2] == SENTINEL && pixel[3] == SENTINEL) {
                fprintf(stderr, "%s: frame %u: a pixel was not drawn\n", old_path, f);
                exit(1);
            }
            *odd += !(isfinite(pixel[0]) && isfinite(pixel[1]) && isfinite(pixel[2]) && isfinite(pixel[3]));
            varied += i % WIDTH && memcmp(pixel, pixel - 4, 12);
        }
    }
    if (varied < FRAMES * WIDTH * HEIGHT * 3 / 4) {
        fprintf(stderr, "%s: the picture does not follow the inputs (%u pixels differ from their neighbour)\n", old_path, varied);
        exit(1);
    }
    ID3D11InputLayout_Release(input);
    ID3D11VertexShader_Release(vertex);
    free(vs.code); free(old.code); free(new.code);
    return FRAMES * WIDTH * HEIGHT * 4;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    OK(D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION, &device, NULL, &ctx));
    D3D11_TEXTURE2D_DESC desc = {WIDTH, HEIGHT, 1, 1, DXGI_FORMAT_R32G32B32A32_FLOAT, {1, 0}, D3D11_USAGE_DEFAULT,
                                 D3D11_BIND_RENDER_TARGET, 0, 0};
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &target));
    desc.Usage = D3D11_USAGE_STAGING;
    desc.BindFlags = 0;
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &staging));
    D3D11_RASTERIZER_DESC raster = {.FillMode = D3D11_FILL_SOLID, .CullMode = D3D11_CULL_NONE, .DepthClipEnable = TRUE};
    ID3D11RasterizerState *state;
    OK(ID3D11Device_CreateRasterizerState(device, &raster, &state));
    ID3D11DeviceContext_RSSetState(ctx, state);
    D3D11_VIEWPORT viewport = {0, 0, WIDTH, HEIGHT, 0, 1};
    ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
    static Frame frames[FRAMES];
    for (UINT f = 0; f < FRAMES; ++f) frames[f] = frame(f);
    FILE *list = fopen(argv[1], "r");
    if (!list) { perror(argv[1]); return 1; }
    static char vs_path[1024], old_path[1024], new_path[1024];
    UINT pairs = 0, floats = 0, odd = 0;
    while (fscanf(list, "%1023s %1023s %1023s", vs_path, old_path, new_path) == 3) {
        floats += compare(vs_path, old_path, new_path, frames, &odd);
        ++pairs;
    }
    if (!pairs) return 1;
    printf("%u pairs of programs draw the same %u floats, bit for bit (%d frames of %d x %d pixels each; "
           "%u pixels are not finite numbers, the same ones in both)\n", pairs, floats, FRAMES, WIDTH, HEIGHT, odd);
    return 0;
}
