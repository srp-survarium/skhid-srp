/* Exercise the packaged temporal resolve through D3D11: made-up opaque frames
 * with their two depths and motions, each result fed back as the history, as
 * exe patch 451 does. Then the presentation shader. */
#define COBJMACROS
#include <d3d11.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define OK(call) do { HRESULT hr = (call); if (FAILED(hr)) { \
    fprintf(stderr, "%s failed (%lx)\n", #call, (long)hr); exit(1); } } while (0)

enum { W = 64, H = 56 };
typedef struct { BYTE r, g, b, a; } Pixel;

static ID3D11Device *device;
static ID3D11DeviceContext *ctx;

static ID3D11Texture2D *sized(DXGI_FORMAT format, UINT bind, UINT w, UINT h) {
    D3D11_TEXTURE2D_DESC desc = {
        .Width = w, .Height = h, .MipLevels = 1, .ArraySize = 1, .SampleDesc = {1, 0},
        .Format = format, .BindFlags = bind, .Usage = bind ? D3D11_USAGE_DEFAULT : D3D11_USAGE_STAGING,
        .CPUAccessFlags = bind ? 0 : D3D11_CPU_ACCESS_READ,
    };
    ID3D11Texture2D *tex;
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &tex));
    return tex;
}

static ID3D11Texture2D *texture(DXGI_FORMAT format, UINT bind) {
    return sized(format, bind, W, H);
}

static size_t read_shader(const char *path, BYTE *code, size_t room) {
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); exit(1); }
    size_t n = fread(code, 1, room, f);
    if (n == room || ferror(f)) { fprintf(stderr, "cannot read %s\n", path); exit(1); }
    fclose(f);
    return n;
}

static ID3D11PixelShader *packaged_shader(const char *path) {
    static BYTE code[128 * 1024];
    ID3D11PixelShader *ps;
    size_t n = read_shader(path, code, sizeof(code));
    UINT records;
    if (n < sizeof(records)) exit(1);
    memcpy(&records, code, sizeof(records));
    size_t header = 4 + 264ull * records;
    if (header >= n) exit(1);
    OK(ID3D11Device_CreatePixelShader(device, code + header, n - header, NULL, &ps));
    return ps;
}

/* The four-display-pixel waves in red and green should survive a half-pixel
 * pan. Blue alternates at the source Nyquist frequency and should fade when
 * downsampling. Compare RMS over all eight phases, away from clamped borders. */
static void check_detail(ID3D11Resource *src, ID3D11Resource *out, ID3D11Resource *read,
                         int width, int height, int percent) {
    double horizontal = 0, vertical = 0, alias = 0;
    int count = 0;
    Pixel color[H][W];
    for (int t = 0; t < 8; ++t) {
        for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
            double u = (x + .5) * width / W - t * .5;
            double v = (y + .5) * height / H - t * .5;
            color[y][x] = (Pixel){128 + lround(48 * cos(1.570796327 * u)),
                                  128 + lround(48 * cos(1.570796327 * v)),
                                  (x & 1) ? 96 : 160, 24};
        }
        ID3D11DeviceContext_UpdateSubresource(ctx, src, 0, NULL, color, sizeof(color[0]), 0);
        ID3D11DeviceContext_Draw(ctx, 3, 0);
        ID3D11DeviceContext_CopyResource(ctx, read, out);
        D3D11_MAPPED_SUBRESOURCE mapped;
        OK(ID3D11DeviceContext_Map(ctx, read, 0, D3D11_MAP_READ, 0, &mapped));
        for (int y = 3; y < height - 3; ++y) {
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + y * mapped.RowPitch);
            for (int x = 3; x < width - 3; ++x) {
                Pixel p = row[x];
                if (p.a != 255 || (percent == 100 && memcmp(&p, &color[y][x], 3))) {
                    fprintf(stderr, "present %d%% changed alpha or native colour at %d,%d\n", percent, x, y);
                    exit(1);
                }
                horizontal += (p.r - 128) * (p.r - 128);
                vertical += (p.g - 128) * (p.g - 128);
                alias += (p.b - 128) * (p.b - 128);
                ++count;
            }
        }
        ID3D11DeviceContext_Unmap(ctx, read, 0);
    }
    double h = sqrt(2 * horizontal / count) / 48, v = sqrt(2 * vertical / count) / 48;
    double residual = sqrt(alias / count) / 32;
    printf("D3D11 detail %d%%: horizontal %.3f, vertical %.3f, alternating %.3f\n", percent, h, v, residual);
    if (h < .925 || h > 1.04 || v < .925 || v > 1.04 ||
        (percent == 125 && residual > .39) || (percent == 150 && residual > .30)) exit(1);
}

/* The program's constants, as frame_resolve.rs names them. */
typedef struct { float view[3][4], lens[4], held[4], frame[4], draw[4]; } Constants;

/* Two flat layers: a slanted half plane at 2 m (red) over a wall at 20 m
 * (grey), or a wire under a pixel wide in its place. */
enum { FRONT = 2, BACK = 20 };
static const float RED[3] = {.8f, .05f, .05f}, GREY[3] = {.2f, .2f, .2f};

typedef struct {
    const char *name;
    double front, back;   /* pixels a frame each layer moves right */
    int object;           /* the front layer moves by a vector of its own */
    int wire, pair;
    int cut;              /* the frame whose kept depths are of another place */
    int percent;          /* the render scale where it is below 100: fewer samples than pixels */
    int slot;             /* the front is the wall and the wire a gap in it to what is behind */
    int turn;             /* the eye turns: both layers move `front` pixels a frame */
    int rest;             /* the front layer rests until frame 24 */
} Scene;

static const Scene scenes[] = {
    {"still edge", 0, 0, 0, 0, 0, 0},
    {"still wire", 0, 0, 0, 1, 0, 0},
    {"still slot", 0, 0, 0, 1, 0, 0, .slot = 1},
    {"turning edge", 1.37, 0, 0, 0, 0, 0, .turn = 1},
    {"turning wire", 1.37, 0, 0, 1, 0, 0, .turn = 1},
    {"turning slot", 1.37, 0, 0, 1, 0, 0, .slot = 1, .turn = 1},
    {"camera", -.70, -.07, 0, 0, 0, 0},
    {"object that starts", -6, 0, 1, 0, 0, 0, .rest = 1},
    {"moving object", .60, 0, 1, 0, 0, 0},
    {"two samples", 0, 0, 0, 0, 1, 0},
    {"cut", 0, 0, 0, 0, 0, 40},
    {"67% still edge", 0, 0, 0, 0, 0, 0, 67},
    {"67% still wire", 0, 0, 0, 1, 0, 0, 67},
    {"67% camera", -.70, -.07, 0, 0, 0, 0, 67},
    {"67% moving object", .60, 0, 1, 0, 0, 0, 67},
    {"67% cut", 0, 0, 0, 0, 0, 40, 67},
    {"85% still edge", 0, 0, 0, 0, 0, 0, 85},
    {"85% camera", -.70, -.07, 0, 0, 0, 0, 85},
};

/* taa_accumulate.rs's places: the Halton sequence less a half. */
static double halton(int i, int base) {
    double f = 1, r = 0;
    for (; i; i /= base) r += (f /= base) * (i % base);
    return r - .5;
}

static double line(const Scene *s, int t, double y) {
    return 26 + .223 * y + s->front * (s->rest && t < 24 ? 0 : t - 24);
}

static int is_front(const Scene *s, int t, double x, double y) {
    double d = x - line(s, t, y);
    return s->wire ? (fabs(d) < .2) != s->slot : d < 0;
}

/* The camera's own movement is what moves the wall; the front layer, ten
 * times nearer, moves ten times as far unless it is an object. */
static void draw(const Scene *s, int t, int w, int h, double jx, double jy, float depth[][W], float motion[][W][4], float colour[][W][4]) {
    for (int y = 0; y < h; ++y) for (int x = 0; x < w; ++x) {
        int front = is_front(s, t, (x + .5 - jx) * W / w, (y + .5 - jy) * H / h);
        depth[y][x] = front ? FRONT : BACK;
        memset(motion[y][x], 0, sizeof(motion[y][x]));
        if (front && s->object) {
            motion[y][x][0] = s->rest && t <= 24 ? 0 : s->front / W;
            motion[y][x][2] = 1;
            motion[y][x][3] = FRONT;
        }
        if (colour) {
            memcpy(colour[y][x], front ? RED : GREY, sizeof(RED));
            colour[y][x][3] = .5f;
        }
    }
}

static void fail(const Scene *s, int t, int x, int y, const char *what, float got) {
    fprintf(stderr, "%s, frame %d at %d,%d: %s %.4f\n", s->name, t, x, y, what, got);
    exit(1);
}

static void check_resolve(ID3D11PixelShader *ps) {
    enum { LIGHT = 2, GLOSS, LIGHT_HISTORY, SAMPLED_DEPTH, SAMPLED_MOTION, CURRENT, HISTORY, KEPT, ADAPTED, COUNT };
    const DXGI_FORMAT half = DXGI_FORMAT_R16G16B16A16_FLOAT, full = DXGI_FORMAT_R32G32B32A32_FLOAT, one = DXGI_FORMAT_R32_FLOAT;
    const DXGI_FORMAT formats[COUNT] = {one, full, full, full, half, one, full, full, half, one, one};
    ID3D11Resource *src[COUNT], *out[2];
    ID3D11ShaderResourceView *views[COUNT];
    ID3D11RenderTargetView *rt[2];
    for (int i = 0; i < COUNT; ++i) {
        int size = i == ADAPTED ? 1 : 0;
        src[i] = (ID3D11Resource *)sized(formats[i], D3D11_BIND_SHADER_RESOURCE, size ? 1 : W, size ? 1 : H);
        OK(ID3D11Device_CreateShaderResourceView(device, src[i], NULL, &views[i]));
    }
    for (int i = 0; i < 2; ++i) {
        out[i] = (ID3D11Resource *)texture(half, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE);
        OK(ID3D11Device_CreateRenderTargetView(device, out[i], NULL, &rt[i]));
    }
    const float luminance = .5f;
    ID3D11DeviceContext_UpdateSubresource(ctx, src[ADAPTED], 0, NULL, &luminance, sizeof(float), 0);
    /* The picture is a float target: read it as floats through a second one. */
    ID3D11Resource *wide = (ID3D11Resource *)texture(full, 0);
    ID3D11Resource *wideOut = (ID3D11Resource *)texture(full, D3D11_BIND_RENDER_TARGET);
    ID3D11RenderTargetView *wideTarget;
    OK(ID3D11Device_CreateRenderTargetView(device, wideOut, NULL, &wideTarget));
    ID3D11Resource *lightOut = (ID3D11Resource *)texture(full, D3D11_BIND_RENDER_TARGET);
    ID3D11Resource *glossOut = (ID3D11Resource *)texture(full, D3D11_BIND_RENDER_TARGET);
    ID3D11RenderTargetView *lightTarget, *glossTarget;
    OK(ID3D11Device_CreateRenderTargetView(device, lightOut, NULL, &lightTarget));
    OK(ID3D11Device_CreateRenderTargetView(device, glossOut, NULL, &glossTarget));
    ID3D11Buffer *cb;
    D3D11_BUFFER_DESC buffer = {.BindFlags = D3D11_BIND_CONSTANT_BUFFER, .ByteWidth = sizeof(Constants)};
    OK(ID3D11Device_CreateBuffer(device, &buffer, NULL, &cb));
    ID3D11DeviceContext_PSSetShader(ctx, ps, NULL, 0);
    ID3D11DeviceContext_PSSetConstantBuffers(ctx, 0, 1, &cb);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 2, views);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 113, 9, views + 2);
    static float depth[H][W], motion[H][W][4], colour[H][W][4], shown[H][W], other[H][W], light[H][W][4], gloss[H][W][4], lit[H][W][2];
    for (size_t n = 0; n < sizeof(scenes) / sizeof(*scenes); ++n) {
        const Scene *s = &scenes[n];
        double thin = 0, thinSquares = 0, turned = 0;
        int rows = 0, pixels = 0;
        double jump = 0, error = 0, trail = 0, lightJump = 0, lightTrail = 0;
        int counted = 0;
        /* what the lit frame is drawn into has the samples' size */
        int w = s->percent ? (W * s->percent + 100) / 200 * 2 : W, h = s->percent ? (H * s->percent + 100) / 200 * 2 : H;
        int cycle = (int)ceil(8. * W * H / (w * h));
        const int sampled[] = {LIGHT, GLOSS, SAMPLED_DEPTH, SAMPLED_MOTION, CURRENT};
        for (size_t i = 0; i < sizeof(sampled) / sizeof(*sampled); ++i) {
            int at = sampled[i];
            ID3D11ShaderResourceView_Release(views[at]);
            ID3D11Resource_Release(src[at]);
            src[at] = (ID3D11Resource *)sized(formats[at], D3D11_BIND_SHADER_RESOURCE, w, h);
            OK(ID3D11Device_CreateShaderResourceView(device, src[at], NULL, &views[at]));
        }
        ID3D11DeviceContext_PSSetShaderResources(ctx, 113, 9, views + 2);
        for (int t = 0; t < 48; ++t) {
            double jx = s->pair ? (t & 1 ? -.25 : .25) : halton(t % cycle + 1, 2);
            double jy = s->pair ? (t & 1 ? -.25 : .25) : -halton(t % cycle + 1, 3);
            draw(s, t, w, h, jx, jy, depth, motion, colour);
            ID3D11DeviceContext_UpdateSubresource(ctx, src[SAMPLED_DEPTH], 0, NULL, depth, sizeof(depth[0]), 0);
            ID3D11DeviceContext_UpdateSubresource(ctx, src[SAMPLED_MOTION], 0, NULL, motion, sizeof(motion[0]), 0);
            ID3D11DeviceContext_UpdateSubresource(ctx, src[CURRENT], 0, NULL, colour, sizeof(colour[0]), 0);
            for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
                int front = depth[y][x] == FRONT;
                light[y][x][0] = light[y][x][1] = light[y][x][2] = front ? 3 : .25f;
                gloss[y][x][1] = front ? .9f : .3f;
            }
            ID3D11DeviceContext_UpdateSubresource(ctx, src[LIGHT], 0, NULL, light, sizeof(light[0]), 0);
            ID3D11DeviceContext_UpdateSubresource(ctx, src[GLOSS], 0, NULL, gloss, sizeof(gloss[0]), 0);
            draw(s, t, W, H, 0, 0, depth, motion, NULL);
            ID3D11DeviceContext_UpdateSubresource(ctx, src[0], 0, NULL, depth, sizeof(depth[0]), 0);
            ID3D11DeviceContext_UpdateSubresource(ctx, src[1], 0, NULL, motion, sizeof(motion[0]), 0);
            Constants c = {
                .view = {{1, 0, s->turn ? -s->front * 2 / W : 0, -s->back * 2 / W * BACK}, {0, 1, 0, 0}, {0, 0, 1, 0}}, .lens = {1, 1, 1, 1},
                .held = {.12f, .0024f, .1f, 1.0001f},
                .frame = {s->pair ? 0 : jx, s->pair ? 0 : jy, (s->pair ? 2 : 1) * (t ? 1 : -1), 980},
                .draw = {s->percent ? (t ? 2 : 1) : 0},
            };
            ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb, 0, NULL, &c, 0, 0);
            if (s->cut && t == s->cut) {
                for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) other[y][x] = 7;
                ID3D11DeviceContext_UpdateSubresource(ctx, src[KEPT], 0, NULL, other, sizeof(other[0]), 0);
            }
            /* Below 100% one draw makes the light's history too. */
            ID3D11RenderTargetView *both[3] = {rt[0], wideTarget, s->percent ? rt[1] : NULL};
            ID3D11DeviceContext_OMSetRenderTargets(ctx, 3, both, NULL);
            ID3D11DeviceContext_Draw(ctx, 3, 0);
            /* The light and the gloss by the same histories, then handed back. */
            ID3D11RenderTargetView *lights[2] = {rt[1], NULL};
            ID3D11DeviceContext_OMSetRenderTargets(ctx, 2, lights, NULL);
            if (!s->percent) {
                c.draw[0] = t ? 2 : 1;
                ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb, 0, NULL, &c, 0, 0);
                ID3D11DeviceContext_Draw(ctx, 3, 0);
            }
            ID3D11DeviceContext_CopyResource(ctx, src[LIGHT_HISTORY], out[1]);
            c.draw[0] = 3;
            ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb, 0, NULL, &c, 0, 0);
            lights[0] = lightTarget;
            lights[1] = glossTarget;
            ID3D11DeviceContext_OMSetRenderTargets(ctx, 2, lights, NULL);
            ID3D11DeviceContext_Draw(ctx, 3, 0);
            for (int i = 0; i < 2; ++i) {
                ID3D11DeviceContext_CopyResource(ctx, wide, i ? glossOut : lightOut);
                D3D11_MAPPED_SUBRESOURCE map;
                OK(ID3D11DeviceContext_Map(ctx, wide, 0, D3D11_MAP_READ, 0, &map));
                for (int y = 4; y < H - 4; ++y) {
                    float (*row)[4] = (float (*)[4])((BYTE *)map.pData + y * map.RowPitch);
                    double edge = line(s, t, y + .5);
                    for (int x = 4; x < W - 4; ++x) {
                        /* the light as the foam takes it, sqrt; both 0 to 1 between the two sides */
                        float low = i ? .3f : .5f, high = i ? .9f : sqrtf(3);
                        float share = ((i ? row[x][1] : sqrtf(row[x][0])) - low) / (high - low), was = lit[y][x][i];
                        lit[y][x][i] = share;
                        if (!(share > -.01f && share < 1.01f)) fail(s, t, x, y, "light", share);
                        if (x + .5 > edge + 2) lightTrail = fmax(lightTrail, fabs(share - s->slot));
                        if (!s->wire && x + .5 < edge - 2) lightTrail = fmax(lightTrail, fabs(share - 1));
                        if (t >= 32 && !s->front && !s->cut) lightJump = fmax(lightJump, fabs(share - was));
                    }
                }
                ID3D11DeviceContext_Unmap(ctx, wide, 0);
            }
            ID3D11DeviceContext_CopyResource(ctx, src[HISTORY], out[0]);
            ID3D11DeviceContext_UpdateSubresource(ctx, src[KEPT], 0, NULL, depth, sizeof(depth[0]), 0);
            ID3D11DeviceContext_CopyResource(ctx, wide, wideOut);
            D3D11_MAPPED_SUBRESOURCE map;
            OK(ID3D11DeviceContext_Map(ctx, wide, 0, D3D11_MAP_READ, 0, &map));
            for (int y = 4; y < H - 4; ++y) {
                float (*row)[4] = (float (*)[4])((BYTE *)map.pData + y * map.RowPitch);
                double edge = line(s, t, y + .5), light = 0;
                for (int x = 4; x < W - 4; ++x) {
                    float red = row[x][0], was = shown[y][x];
                    shown[y][x] = red;
                    if (row[x][3] != .5f) fail(s, t, x, y, "alpha", row[x][3]);
                    if (!(red >= .19f && red <= .81f)) fail(s, t, x, y, "red", red);
                    /* Two pixels off the edge there is nothing of the other side. */
                    if (x + .5 > edge + 2) trail = fmax(trail, fabs(red - (s->slot ? RED : GREY)[0]));
                    if (!s->wire && x + .5 < edge - 2) trail = fmax(trail, fabs(red - RED[0]));
                    if (s->cut && t == s->cut && fabs(red - .2f) > 1e-5 && fabs(red - .8f) > 1e-5 && fabs(x + .5 - edge) > 2) fail(s, t, x, y, "cut", red);
                    if (s->turn && t >= 24 && fabs(x + .5 - edge) < 3) {
                        /* the exact share of the pixel, of the row's middle */
                        double share = s->wire ? fmax(0, fmin(x + 1, edge + .2) - fmax(x, edge - .2)) : fmin(1, fmax(0, edge - x));
                        double got = (red - GREY[0]) / (RED[0] - GREY[0]);
                        got = s->slot ? 1 - got : got;
                        light += got;
                        turned += (got - share) * (got - share);
                        ++pixels;
                    }
                    if (t < 24 || s->front || s->cut || fabs(x + .5 - edge) > 1) continue;
                    jump = fmax(jump, fabs(red - was));
                    if (!s->wire) {
                        double covered = fmin(1, fmax(0, edge - x));
                        error += fabs(red - (GREY[0] + (RED[0] - GREY[0]) * covered));
                    } else {
                        error += s->slot ? RED[0] - red : red - GREY[0];
                    }
                    ++counted;
                }
                if (s->turn && s->wire && t >= 24 && edge > 8 && edge < W - 8) {
                    thin += light / .4;
                    thinSquares += light / .4 * light / .4;
                    ++rows;
                }
            }
            ID3D11DeviceContext_Unmap(ctx, wide, 0);
        }
        printf("D3D11 %s: trail %.3f, frame to frame %.3f, mean %.3f\n", s->name, trail, jump, counted ? error / counted : 0);
        printf("D3D11 %s: light trail %.3f, frame to frame %.3f\n", s->name, lightTrail, lightJump);
        if (s->turn) {
            double mean = rows ? thin / rows : 1, uneven = rows ? sqrt(thinSquares / rows - mean * mean) : 0;
            double off = sqrt(turned / pixels);
            printf("D3D11 %s: off the exact share %.3f, the line's light %.2f, uneven %.2f\n", s->name, off, mean, uneven);
            if (off > .12) exit(1);
        }
        /* one sample is at most a seventh of a pixel's history below 100% */
        double most = s->percent ? 1. / 7 : .08;
        /* sqrt is steeper on the wall's dark share, which only a slot's pixels are close to */
        if (lightTrail > (s->turn ? .015 : .01) || lightJump > (s->percent ? 1. / 7 : s->slot ? .12 : .1)) exit(1);
        if (trail > .01 || (!s->pair && jump > most) || (counted && !s->wire && error / counted > .12)
            || (s->wire && error / counted < .02)) exit(1);
    }
}

int main(void) {
    OK(D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION,
                         &device, NULL, &ctx));
    static BYTE code[128 * 1024];
    ID3D11VertexShader *vs;
    size_t n = read_shader("quad.dxbc", code, sizeof(code));
    OK(ID3D11Device_CreateVertexShader(device, code, n, NULL, &vs));
    ID3D11DeviceContext_VSSetShader(ctx, vs, NULL, 0);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    D3D11_VIEWPORT viewport = {0, 0, W, H, 0, 1};
    ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
    check_resolve(packaged_shader("taa.blob"));

    D3D11_SAMPLER_DESC sampler = {
        .Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR, .AddressU = D3D11_TEXTURE_ADDRESS_CLAMP,
        .AddressV = D3D11_TEXTURE_ADDRESS_CLAMP, .AddressW = D3D11_TEXTURE_ADDRESS_CLAMP,
    };
    ID3D11SamplerState *linear;
    OK(ID3D11Device_CreateSamplerState(device, &sampler, &linear));
    ID3D11DeviceContext_PSSetSamplers(ctx, 0, 1, &linear);
    const DXGI_FORMAT rgba = DXGI_FORMAT_R8G8B8A8_UNORM;
    ID3D11Resource *src = (ID3D11Resource *)texture(rgba, D3D11_BIND_SHADER_RESOURCE);
    ID3D11Resource *out = (ID3D11Resource *)texture(rgba, D3D11_BIND_RENDER_TARGET), *read = (ID3D11Resource *)texture(rgba, 0);
    ID3D11ShaderResourceView *view;
    OK(ID3D11Device_CreateShaderResourceView(device, src, NULL, &view));
    ID3D11RenderTargetView *rt;
    OK(ID3D11Device_CreateRenderTargetView(device, out, NULL, &rt));
    ID3D11DeviceContext_OMSetRenderTargets(ctx, 1, &rt, NULL);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &view);
    ID3D11DeviceContext_PSSetShader(ctx, packaged_shader("present.blob"), NULL, 0);
    for (int quarters = 4; quarters <= 6; ++quarters) {
        int width = W * 4 / quarters, height = H * 4 / quarters;
        viewport.Width = width;
        viewport.Height = height;
        ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
        check_detail(src, out, read, width, height, quarters * 25);
    }
    return 0;
}
