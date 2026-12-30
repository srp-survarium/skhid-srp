/* Check the packaged SM4 depth and trace passes on a software D3D11
 * device. The last columns and rows need to survive six reductions. */
#define COBJMACROS
#include <d3d11.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define OK(call) do { HRESULT hr = (call); if (FAILED(hr)) { \
    fprintf(stderr, "%s failed (%lx)\n", #call, (long)hr); exit(1); } } while (0)

enum { W = 191, H = 1079, LEVELS = 6 };
typedef struct {
    ID3D11Resource *resource;
    ID3D11ShaderResourceView *input;
    ID3D11RenderTargetView *output;
} Image;

static ID3D11Device *device;
static ID3D11DeviceContext *ctx;
static ID3D11PixelShader *first, *reduce;
static Image pyramid[LEVELS];
static float depth[H][W];

static size_t read_file(const char *path, BYTE *code, size_t room) {
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); exit(1); }
    size_t n = fread(code, 1, room, f);
    if (n == room || ferror(f)) { fprintf(stderr, "cannot read %s\n", path); exit(1); }
    fclose(f);
    return n;
}

static ID3D11PixelShader *program(const char *path) {
    BYTE code[16384];
    size_t size = read_file(path, code, sizeof(code));
    /* No include records for the reflection programs. */
    if (size < 8 || memcmp(code, "\0\0\0\0DXBC", 8)) exit(1);
    ID3D11PixelShader *ps;
    OK(ID3D11Device_CreatePixelShader(device, code + 4, size - 4, NULL, &ps));
    return ps;
}

static Image image(UINT w, UINT h, DXGI_FORMAT format, UINT bind) {
    D3D11_TEXTURE2D_DESC desc = {
        .Width = w, .Height = h, .MipLevels = 1, .ArraySize = 1, .SampleDesc = {1, 0},
        .Format = format, .BindFlags = bind, .Usage = bind ? D3D11_USAGE_DEFAULT : D3D11_USAGE_STAGING,
        .CPUAccessFlags = bind ? 0 : D3D11_CPU_ACCESS_READ,
    };
    ID3D11Texture2D *tex;
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &tex));
    Image result = {.resource = (ID3D11Resource *)tex};
    if (bind & D3D11_BIND_SHADER_RESOURCE)
        OK(ID3D11Device_CreateShaderResourceView(device, result.resource, NULL, &result.input));
    if (bind & D3D11_BIND_RENDER_TARGET)
        OK(ID3D11Device_CreateRenderTargetView(device, result.resource, NULL, &result.output));
    return result;
}

static void draw(ID3D11PixelShader *ps, UINT w, UINT h, ID3D11ShaderResourceView **sources, UINT count,
                 ID3D11RenderTargetView *color, ID3D11RenderTargetView *confidence) {
    ID3D11RenderTargetView *targets[] = {color, confidence};
    D3D11_VIEWPORT viewport = {0, 0, w, h, 0, 1};
    ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
    ID3D11DeviceContext_OMSetRenderTargets(ctx, confidence ? 2 : 1, targets, NULL);
    ID3D11DeviceContext_PSSetShader(ctx, ps, NULL, 0);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, count, sources);
    ID3D11DeviceContext_Draw(ctx, 3, 0);
    ID3D11DeviceContext_OMSetRenderTargets(ctx, 0, NULL, NULL);
    ID3D11ShaderResourceView *none[10] = {0};
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, count, none);
}

static D3D11_MAPPED_SUBRESOURCE read_image(Image src, Image staging) {
    D3D11_MAPPED_SUBRESOURCE result;
    ID3D11DeviceContext_CopyResource(ctx, staging.resource, src.resource);
    OK(ID3D11DeviceContext_Map(ctx, staging.resource, 0, D3D11_MAP_READ, 0, &result));
    return result;
}

static void build(Image position) {
    ID3D11DeviceContext_UpdateSubresource(ctx, position.resource, 0, NULL, depth, sizeof(depth[0]), 0);
    ID3D11ShaderResourceView *previous = position.input;
    for (UINT i = 0; i < LEVELS; ++i) {
        draw(i ? reduce : first, W >> (i + 1), H >> (i + 1), &previous, 1, pyramid[i].output, NULL);
        previous = pyramid[i].input;
    }
}

static void check_edges(Image position) {
    /* Each blocker rounds up in round-to-nearest mode. Check for the
     * preceding half value instead, in just the cell it belongs to. */
    for (int y = 0; y < H; ++y)
        for (int x = 0; x < W; ++x) depth[y][x] = 14;
    depth[0][W - 1] = 1.0018f;
    depth[H - 1][0] = 2.0036f;
    depth[H - 1][W - 1] = 4.0072f;
    build(position);
    for (int level = 2; level <= LEVELS; ++level) {
        int w = W >> level, h = H >> level;
        Image staging = image(w, h, DXGI_FORMAT_R16G16B16A16_FLOAT, 0);
        D3D11_MAPPED_SUBRESOURCE data = read_image(pyramid[level - 1], staging);
        for (int y = 0; y < h; ++y) {
            const WORD *row = (const WORD *)((BYTE *)data.pData + data.RowPitch * y);
            for (int x = 0; x < w; ++x) {
                WORD expected = 0x4b00; /* 14 */
                if (y == 0 && x == w - 1) expected = 0x3c01;
                if (y == h - 1 && x == 0) expected = 0x4001;
                if (y == h - 1 && x == w - 1) expected = 0x4401;
                if (row[4*x] != expected || row[4*x+1] != 0) {
                    fprintf(stderr, "level %d, cell (%d,%d), got %04x + %04x, wanted %04x\n",
                            level, x, y, row[4*x], row[4*x+1], expected);
                    exit(1);
                }
            }
        }
        ID3D11DeviceContext_Unmap(ctx, staging.resource, 0);
        ID3D11Resource_Release(staging.resource);
    }
}

static void check_wall(Image position) {
    const UINT in = D3D11_BIND_SHADER_RESOURCE, out = D3D11_BIND_RENDER_TARGET;
    static UINT normals[H][W], materials[H][W];
    Image normal = image(W, H, DXGI_FORMAT_R16G16_FLOAT, in);
    Image parameters = image(W, H, DXGI_FORMAT_R8G8B8A8_UNORM, in);
    Image mask = image(W, H, DXGI_FORMAT_R8_UNORM, in | out);
    Image color = image(W, H, DXGI_FORMAT_R11G11B10_FLOAT, out);
    Image valid = image(W, H, DXGI_FORMAT_R8_UNORM, out);
    Image staging = image(W, H, DXGI_FORMAT_R8_UNORM, 0);
    ID3D11PixelShader *surface = program("smooth_mask.blob"), *trace = program("smooth_trace.blob");

    enum Scene { EMPTY_FLOOR, WALL, POST };
    const char *names[] = {"empty floor", "wall", "wall beside a post"};
    for (enum Scene scene = EMPTY_FLOOR; scene <= POST; ++scene) {
        int wall = scene != EMPTY_FLOOR;
        for (int y = 0; y < H; ++y) {
            float slope = (2.0f * y + 1) / H - 1;
            float z = wall ? 14 : 1500;
            int floor = slope > 0 && 1.6f / slope < z;
            for (int x = 0; x < W; ++x) {
                depth[y][x] = floor ? 1.6f / slope : z;
                /* Packed view normals (0,1,0) and (0,0,-1). */
                normals[y][x] = floor ? 0x3ad43800 : 0x38003800;
                materials[y][x] = floor ? 0xff003712 : 0xff00d212;
                if (scene == POST && x == 110) {
                    depth[y][x] = 0.75f;
                    normals[y][x] = 0x38003800;
                    materials[y][x] = 0xff00d212;
                }
            }
        }
        ID3D11DeviceContext_UpdateSubresource(ctx, normal.resource, 0, NULL, normals, sizeof(normals[0]), 0);
        ID3D11DeviceContext_UpdateSubresource(ctx, parameters.resource, 0, NULL, materials, sizeof(materials[0]), 0);
        ID3D11ShaderResourceView *mask_in[] = {parameters.input, position.input, normal.input};
        build(position);
        draw(surface, W, H, mask_in, 3, mask.output, NULL);
        /* Only the R8 confidence target matters here. Reuse the material
         * colours as a source texture for the other output. */
        ID3D11ShaderResourceView *inputs[] = {
            position.input, normal.input, pyramid[0].input, pyramid[1].input, pyramid[2].input,
            pyramid[3].input, pyramid[4].input, pyramid[5].input, parameters.input, mask.input,
        };
        draw(trace, W, H, inputs, 10, color.output, valid.output);
        D3D11_MAPPED_SUBRESOURCE data = read_image(valid, staging);
        UINT checked = 0, wrong = 0;
        for (int y = 0; y < H; ++y) {
            const BYTE *row = (const BYTE *)data.pData + data.RowPitch * y;
            double target = H - (y + 0.5) + H * 1.6 / 14;
            if (wall && y + 0.5 - target < 3) continue;
            for (int x = 1; x < W - 1; ++x) {
                /* These vertical rays share the 64-wide cell with
                 * the post but stay in the other 32-wide child. */
                if (scene == POST && (x < 64 || x >= 96)) continue;
                if ((row[x] > 0) != wall) ++wrong;
                ++checked;
            }
        }
        ID3D11DeviceContext_Unmap(ctx, staging.resource, 0);
        printf("%s, %u wrong of %u rays\n", names[scene], wrong, checked);
        if (!checked || wrong) exit(1);
    }
}

enum { SIDE = 65, X = SIDE / 2, Y = 49 };
typedef struct { float r, g, b, a; } Pixel;

static void check_pixel(Image output, Image staging, Pixel expected, const char *test) {
    D3D11_MAPPED_SUBRESOURCE data = read_image(output, staging);
    Pixel p = ((Pixel *)((BYTE *)data.pData + data.RowPitch * Y))[X];
    ID3D11DeviceContext_Unmap(ctx, staging.resource, 0);
    if (!(fabsf(p.r - expected.r) < 0.001f && fabsf(p.g - expected.g) < 0.001f &&
          fabsf(p.b - expected.b) < 0.001f && fabsf(p.a - expected.a) < 0.001f)) {
        fprintf(stderr, "%s got (%g,%g,%g,%g), wanted (%g,%g,%g,%g)\n", test, p.r, p.g, p.b, p.a,
                expected.r, expected.g, expected.b, expected.a);
        exit(1);
    }
}

static void fill(Image dest, Pixel value) {
    const float rgba[] = {value.r, value.g, value.b, value.a};
    ID3D11DeviceContext_ClearRenderTargetView(ctx, dest.output, rgba);
}

static void put(Image dest, int x, int y, Pixel value) {
    D3D11_BOX box = {x, y, 0, x + 1, y + 1, 1};
    ID3D11DeviceContext_UpdateSubresource(ctx, dest.resource, 0, &box, &value, sizeof(value), 0);
}

static void check_high_lighting(void) {
    const UINT in = D3D11_BIND_SHADER_RESOURCE, out = D3D11_BIND_RENDER_TARGET;
    const DXGI_FORMAT fmt = DXGI_FORMAT_R32G32B32A32_FLOAT;
    Image parameters = image(SIDE, SIDE, fmt, in | out), normal = image(SIDE, SIDE, fmt, in | out);
    Image z = image(SIDE, SIDE, fmt, in | out), mask = image(SIDE, SIDE, fmt, in | out);
    Image color = image(SIDE, SIDE, fmt, in | out), confidence = image(SIDE, SIDE, fmt, in | out);
    Image brdf = image(SIDE, SIDE, fmt, in | out), result = image(SIDE, SIDE, fmt, out);
    Image staging = image(SIDE, SIDE, fmt, 0);
    ID3D11PixelShader *compose = program("high_light_compose.blob");
    ID3D11PixelShader *trace = program("high_light_trace.blob"), *resolve = program("high_light_resolve.blob");
    ID3D11ShaderResourceView *layers[] = {parameters.input, color.input, confidence.input};
    fill(color, (Pixel){0.125f, 0.25f, 0.5f, 0});
    for (int i = 0; i <= 4; ++i) {
        float s = i * 0.25f;
        fill(parameters, (Pixel){0.04f, 0.2f, 0, s});
        for (int on = 0; on <= 1; ++on) {
            fill(confidence, (Pixel){8 * on, 4 * on, 0, 0});
            draw(compose, SIDE, SIDE, layers, 3, result.output, NULL);
            check_pixel(result, staging, (Pixel){0.125f + s * 8 * on, 0.25f + s * 4 * on, 0.5f, 0},
                        "local highlight over existing specular layer");
        }
    }

    D3D11_SAMPLER_DESC sampler = {.Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        .AddressU = D3D11_TEXTURE_ADDRESS_CLAMP, .AddressV = D3D11_TEXTURE_ADDRESS_CLAMP,
        .AddressW = D3D11_TEXTURE_ADDRESS_CLAMP, .ComparisonFunc = D3D11_COMPARISON_NEVER};
    ID3D11SamplerState *linear;
    OK(ID3D11Device_CreateSamplerState(device, &sampler, &linear));
    ID3D11SamplerState *samplers[] = {linear, linear};
    ID3D11DeviceContext_PSSetSamplers(ctx, 0, 2, samplers);
    float projection[4][4] = {{1}, {0, 1}, {0, 0, 1}, {0, 0, 1}};
    D3D11_BUFFER_DESC desc = {.BindFlags = D3D11_BIND_CONSTANT_BUFFER, .ByteWidth = sizeof(projection)};
    ID3D11Buffer *cb;
    OK(ID3D11Device_CreateBuffer(device, &desc, NULL, &cb));
    ID3D11DeviceContext_PSSetConstantBuffers(ctx, 0, 1, &cb);

    /* Reflection in a horizontal floor cannot change screen column.
     * The red ramp measures subpixel drift. Green detects a false miss. */
    static Pixel frame[SIDE][SIDE];
    for (int y = 0; y < SIDE; ++y)
        for (int x = 0; x < SIDE; ++x) frame[y][x] = (Pixel){x, 1, 0, 0};
    ID3D11DeviceContext_UpdateSubresource(ctx, color.resource, 0, NULL, frame, sizeof(frame[0]), 0);
    ID3D11ShaderResourceView *scene[] = {parameters.input, z.input, normal.input, color.input};
    fill(normal, (Pixel){0.5f, 0.85355339f, 0, 0});
    fill(z, (Pixel){6, 0, 0, 0});
    const float offsets[][2] = {{0, -1.f/6}, {-0.25f, 1.f/6}, {0.25f, -7.f/18}, {-0.375f, -1.f/18},
                                {0.125f, 5.f/18}, {-0.125f, -5.f/18}, {0.375f, 1.f/18}, {-0.4375f, 7.f/18}, {0, 0}};
    for (size_t i = 0; i < sizeof(offsets) / sizeof(*offsets); ++i) {
        projection[0][2] = 2 * offsets[i][0] / SIDE;
        projection[1][2] = 2 * offsets[i][1] / SIDE;
        ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb, 0, NULL, projection, 0, 0);
        float slope = (2.f * Y + 1) / SIDE - 1 + projection[1][2];
        put(z, X, Y, (Pixel){1.6f / slope, 0, 0, 0});
        draw(trace, SIDE, SIDE, scene, 4, result.output, confidence.output);
        check_pixel(result, staging, (Pixel){X, 1, 0, 0}, "projection jitter");
    }
    fill(z, (Pixel){1500, 0, 0, 0});
    put(z, X, Y, (Pixel){3, 0, 0, 0});
    draw(trace, SIDE, SIDE, scene, 4, result.output, confidence.output);
    check_pixel(result, staging, (Pixel){0}, "empty reflection");
    check_pixel(confidence, staging, (Pixel){0}, "empty confidence");

    ID3D11ShaderResourceView *filter[] = {parameters.input, z.input, normal.input, mask.input,
                                         color.input, confidence.input, brdf.input};
    fill(z, (Pixel){3, 0, 0, 0});
    fill(mask, (Pixel){1, 0, 0, 0});
    fill(brdf, (Pixel){0, 1, 0, 0});
    fill(color, (Pixel){8, 4, 2, 0});
    fill(parameters, (Pixel){0.04f, 0.2f, 0, 0.25f});
    fill(confidence, (Pixel){1, 0, 0, 0});
    draw(resolve, SIDE, SIDE, filter, 7, result.output, NULL);
    check_pixel(result, staging, (Pixel){2, 1, 0.5f, 1}, "material strength");
    put(z, X + 1, Y, (Pixel){0.5f, 0, 0, 0});
    put(color, X + 1, Y, (Pixel){1000, 500, 100, 0});
    draw(resolve, SIDE, SIDE, filter, 7, result.output, NULL);
    check_pixel(result, staging, (Pixel){2, 1, 0.5f, 1}, "bright silhouette beside receiver");
    /* A 1.6 pixel radius lands closer to the background two columns
     * over. Bilinear colour could still pick up the near silhouette. */
    fill(parameters, (Pixel){0.04f, 0.4f, 0, 0.25f});
    draw(resolve, SIDE, SIDE, filter, 7, result.output, NULL);
    check_pixel(result, staging, (Pixel){2, 1, 0.5f, 1}, "fractional radius at bright silhouette");
    put(confidence, X, Y, (Pixel){0});
    draw(resolve, SIDE, SIDE, filter, 7, result.output, NULL);
    check_pixel(result, staging, (Pixel){0}, "centre miss");
    fill(z, (Pixel){3, 0, 0, 0});
    fill(confidence, (Pixel){0});
    fill(color, (Pixel){0});
    put(confidence, X, Y, (Pixel){1, 0, 0, 0});
    put(color, X, Y, (Pixel){8, 4, 2, 0});
    draw(resolve, SIDE, SIDE, filter, 7, result.output, NULL);
    check_pixel(result, staging, (Pixel){2, 1, 0.5f, 0.25f}, "isolated hit");
    puts("High lighting, local highlights, eight jitter offsets, no jitter, silhouettes, misses and isolated hits passed");
}

int main(void) {
    OK(D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION,
                         &device, NULL, &ctx));
    BYTE code[16384];
    size_t n = read_file("quad.dxbc", code, sizeof(code));
    ID3D11VertexShader *vs;
    OK(ID3D11Device_CreateVertexShader(device, code, n, NULL, &vs));
    ID3D11DeviceContext_VSSetShader(ctx, vs, NULL, 0);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    float eye[4] = {-(float)W / H, 1, 1, 0};
    D3D11_BUFFER_DESC desc = {.BindFlags = D3D11_BIND_CONSTANT_BUFFER, .ByteWidth = sizeof(eye)};
    D3D11_SUBRESOURCE_DATA data = {.pSysMem = eye};
    ID3D11Buffer *cb;
    OK(ID3D11Device_CreateBuffer(device, &desc, &data, &cb));
    ID3D11DeviceContext_PSSetConstantBuffers(ctx, 0, 1, &cb);
    first = program("smooth_depth.blob");
    reduce = program("smooth_reduce.blob");
    for (int i = 0; i < LEVELS; ++i)
        pyramid[i] = image(W >> (i + 1), H >> (i + 1),
                           i ? DXGI_FORMAT_R16G16B16A16_FLOAT : DXGI_FORMAT_R11G11B10_FLOAT,
                           D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET);
    Image position = image(W, H, DXGI_FORMAT_R32_FLOAT, D3D11_BIND_SHADER_RESOURCE);
    check_edges(position);
    check_wall(position);
    check_high_lighting();
    return 0;
}
