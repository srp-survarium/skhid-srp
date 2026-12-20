/* Exercise the packaged pixel shader through D3D11. Feed the RGBA8 result
 * back as history, just like the game's CopyResource before post-processing. */
#define COBJMACROS
#include <d3d11.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#define OK(call) do { HRESULT hr = (call); if (FAILED(hr)) { \
    fprintf(stderr, "%s failed (%lx)\n", #call, (long)hr); exit(1); } } while (0)

enum { W = 64, H = 56, RESET = 1 << 16, CAMERA_ONLY = 1 << 17 };
typedef struct { BYTE r, g, b, a; } Pixel;

static ID3D11Device *device;
static ID3D11DeviceContext *ctx;

static ID3D11Texture2D *texture(DXGI_FORMAT format, UINT bind) {
    D3D11_TEXTURE2D_DESC desc = {
        .Width = W, .Height = H, .MipLevels = 1, .ArraySize = 1, .SampleDesc = {1, 0},
        .Format = format, .BindFlags = bind, .Usage = bind ? D3D11_USAGE_DEFAULT : D3D11_USAGE_STAGING,
        .CPUAccessFlags = bind ? 0 : D3D11_CPU_ACCESS_READ,
    };
    ID3D11Texture2D *tex;
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &tex));
    return tex;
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

/* Four scenes with patch 347's jitter in screen coordinates. First a
 * panning ramp, a stationary roof against sky, a half-pixel branch panning a quarter
 * pixel a frame. Finally the original character diagonal against three
 * backgrounds. Its lower two bands are parts of the same marked mesh. */
static double boundary(double y) {
    return 20 + 0.223 * y;
}

static void jitter_scene(int t, int phase, float depth[][W], Pixel color[][W], float motion[][W][4]) {
    static const double dx[] = {0, -.25, .25, -.375, .125, -.125, .375, -.4375};
    static const double dy[] = {3, -3, 7, 1, -5, 5, -1, -7}; /* eighteenths */
    int world = t < -40, branch = world && t >= -80;
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
        if (t < -120) {
            /* Track two perpendicular ramps at their midpoint while the
             * camera pans one pixel along each axis per frame. */
            int mid = 8 + (t + 160);
            BYTE r = lround(fmin(255, fmax(0, 128 + 32 * (x - mid - dx[phase]))));
            BYTE g = lround(fmin(255, fmax(0, 128 + 32 * (y - mid - dy[phase] / 18))));
            color[y][x] = (Pixel){r, g, 128, 255};
            depth[y][x] = 20;
            continue;
        }
        double d = x + .5 - dx[phase] - boundary(y + .5 - dy[phase] / 18);
        int front = branch ? fabs(d - (t + 80) * .25) < .25 : d < 0;
        BYTE c = front ? 154 : 46;
        color[y][x] = (Pixel){c, c, c, 255};
        if (world) {
            depth[y][x] = front ? 20 : 1500;
        } else {
            depth[y][x] = front ? 2 : y < 18 ? 5 : y < 36 ? 2.4f : 2.01f;
            motion[y][x][2] = front || y >= 18;
        }
    }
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

/* Frame warp (present.ps: srp_frame_warp in cb0, t_srp_frame_depth in t1).
 * A warp never set reads 0; it and the identity must draw render-scale@3's
 * picture byte for byte. */
static ID3D11Buffer *warp_constants;
static const float NO_WARP[12] = {0};
static const float IDENTITY[12] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0};

static void set_warp(const float rows[12]) {
    ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)warp_constants, 0, NULL, rows, 0, 0);
}

/* The bound input through `ps` into a viewport of `width` x `height`. */
static void draw_into(ID3D11PixelShader *ps, ID3D11Resource *out, ID3D11Resource *read,
                      int width, int height, Pixel image[H][W]) {
    D3D11_VIEWPORT viewport = {0, 0, width, height, 0, 1};
    ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
    ID3D11DeviceContext_PSSetShader(ctx, ps, NULL, 0);
    ID3D11DeviceContext_Draw(ctx, 3, 0);
    ID3D11DeviceContext_CopyResource(ctx, read, out);
    D3D11_MAPPED_SUBRESOURCE mapped;
    OK(ID3D11DeviceContext_Map(ctx, read, 0, D3D11_MAP_READ, 0, &mapped));
    for (int y = 0; y < height; ++y)
        memcpy(image[y], (BYTE *)mapped.pData + y * mapped.RowPitch, width * sizeof(Pixel));
    ID3D11DeviceContext_Unmap(ctx, read, 0);
}

static void same_as_old(ID3D11PixelShader *old, ID3D11PixelShader *new, ID3D11Resource *out,
                        ID3D11Resource *read, int width, int height, const char *what) {
    static Pixel a[H][W], b[H][W];
    draw_into(old, out, read, width, height, a);
    for (int i = 0; i < 2; ++i) {
        set_warp(i ? IDENTITY : NO_WARP);
        draw_into(new, out, read, width, height, b);
        for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x)
            if (memcmp(&a[y][x], &b[y][x], sizeof(Pixel))) {
                fprintf(stderr, "present %s at %dx%d, warp %s: %d,%d is %d %d %d against @3's %d %d %d\n", what,
                        width, height, i ? "identity" : "never set", x, y, b[y][x].r, b[y][x].g, b[y][x].b,
                        a[y][x].r, a[y][x].g, a[y][x].b);
                exit(1);
            }
    }
    set_warp(NO_WARP);
}

static unsigned noise_state = 12345;
static BYTE noise(void) {
    noise_state = noise_state * 1103515245u + 12345u;
    return noise_state >> 24;
}

/* A warp of three frame pixels to the right. At 100%: the world comes from
 * three pixels on, the first person (a band of columns 20..27) stays, a
 * fetch on it takes the first world pixel past it, the right edge clamps.
 * At 125% and 150%: on a frame with no first person, the same picture as
 * @3 draws of the frame moved by three pixels. */
static void check_warp(ID3D11PixelShader *old, ID3D11PixelShader *new, ID3D11Resource *colour,
                       ID3D11Resource *depth, ID3D11Resource *out, ID3D11Resource *read) {
    static Pixel image[H][W], moved[H][W], got[H][W], want[H][W];
    static float z[H][W];
    const float shift[12] = {1, 0, 3.f / W, 0, 0, 1, 0, 0, 0, 0, 1, 0};
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
        image[y][x] = (Pixel){x * 3, y * 4, 0, 255};
        z[y][x] = x >= 20 && x < 28 ? .05f : .5f;
    }
    ID3D11DeviceContext_UpdateSubresource(ctx, colour, 0, NULL, image, sizeof(image[0]), 0);
    ID3D11DeviceContext_UpdateSubresource(ctx, depth, 0, NULL, z, sizeof(z[0]), 0);
    set_warp(shift);
    draw_into(new, out, read, W, H, got);
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
        int from = x >= 20 && x < 28 ? x : x + 3 >= W ? W - 1 : x + 3;
        Pixel p = got[y][x];
        int walked = x + 3 >= 20 && x + 3 < 28 && !(x >= 20 && x < 28);
        int ok = walked ? p.r / 3 >= 28 && p.r / 3 <= 30 && p.r % 3 == 0 && p.g == y * 4
                        : abs(p.r - from * 3) <= 1 && p.g == y * 4;
        if (!ok || p.a != 255) {
            fprintf(stderr, "warp 100%% at %d,%d: red %d green %d, %s\n", x, y, p.r, p.g,
                    walked ? "a walk past the first person" : "a fetch");
            exit(1);
        }
    }
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
        image[y][x] = (Pixel){noise(), noise(), noise(), 255};
        z[y][x] = .5f;
    }
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) moved[y][x] = image[y][x + 3 < W ? x + 3 : W - 1];
    ID3D11DeviceContext_UpdateSubresource(ctx, depth, 0, NULL, z, sizeof(z[0]), 0);
    int worst = 0;
    for (int quarters = 5; quarters <= 6; ++quarters) {
        int width = W * 4 / quarters, height = H * 4 / quarters;
        ID3D11DeviceContext_UpdateSubresource(ctx, colour, 0, NULL, image, sizeof(image[0]), 0);
        set_warp(shift);
        draw_into(new, out, read, width, height, got);
        ID3D11DeviceContext_UpdateSubresource(ctx, colour, 0, NULL, moved, sizeof(moved[0]), 0);
        set_warp(NO_WARP);
        draw_into(old, out, read, width, height, want);
        for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
            int middle = (int)((x + .5) * W / width);
            if (middle < 3 || middle + 6 > W - 1) continue;
            int d = max(abs(got[y][x].r - want[y][x].r), max(abs(got[y][x].g - want[y][x].g), abs(got[y][x].b - want[y][x].b)));
            if (d > worst) worst = d;
        }
    }
    printf("D3D11 warp: 100%% fetches, first person and walks as expected; 125%%/150%% against @3 moved, worst %d\n", worst);
    if (worst > 1) exit(1);
    set_warp(NO_WARP);
}

/* A shader resource of `width` x `height` RGBA8 texels. */
static ID3D11Resource *picture_texture(int width, int height, ID3D11ShaderResourceView **view) {
    D3D11_TEXTURE2D_DESC desc = {
        .Width = width, .Height = height, .MipLevels = 1, .ArraySize = 1, .SampleDesc = {1, 0},
        .Format = DXGI_FORMAT_R8G8B8A8_UNORM, .BindFlags = D3D11_BIND_SHADER_RESOURCE, .Usage = D3D11_USAGE_DEFAULT,
    };
    ID3D11Texture2D *tex;
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &tex));
    OK(ID3D11Device_CreateShaderResourceView(device, (ID3D11Resource *)tex, NULL, view));
    return (ID3D11Resource *)tex;
}

/* Frame warp's margin (frame-warp.md, "The margin"): the frame is W x H, the
 * picture shown its middle of `sw` x `sh` from (ox, oy), the first two rows'
 * w of srp_frame_warp. */
static void set_crop(const float rows[12], int ox, int oy) {
    float with[12];
    memcpy(with, rows, sizeof(with));
    with[3] = ox;
    with[7] = oy;
    set_warp(with);
}

static int fail_pixel(const char *what, int percent, int x, int y, Pixel got, Pixel want) {
    fprintf(stderr, "margin %s at %d%%, %d,%d: %d %d %d %d against %d %d %d %d\n", what, percent, x, y,
            got.r, got.g, got.b, got.a, want.r, want.g, want.b, want.a);
    return 1;
}

/* No turn with a margin: @5 draws the frame's middle as @3 draws the middle
 * alone. At 100% byte for byte whatever the margin holds (the output pixel's
 * own texel); at 125% and 150% byte for byte wherever the resolve's 5 x 5 stays
 * in the middle, and everywhere when the margin holds the middle's edge
 * repeated (what @3's clamp reads there). */
static void check_margin_crop(ID3D11PixelShader *old, ID3D11PixelShader *new, ID3D11Resource *frame,
                              ID3D11ShaderResourceView *frame_view, ID3D11Resource *out, ID3D11Resource *read) {
    static Pixel image[H][W], middle[H][W], got[H][W], want[H][W];
    static const struct { int percent, sw, sh, ow, oh; } cases[] = {
        {100, 48, 48, 48, 48}, {100, 40, 52, 40, 52}, {125, 40, 40, 32, 32}, {150, 48, 48, 32, 32},
    };
    for (unsigned c = 0; c < sizeof(cases) / sizeof(cases[0]); ++c) {
        int sw = cases[c].sw, sh = cases[c].sh, ow = cases[c].ow, oh = cases[c].oh, percent = cases[c].percent;
        int ox = (W - sw) / 2, oy = (H - sh) / 2;
        ID3D11ShaderResourceView *middle_view;
        ID3D11Resource *alone = picture_texture(sw, sh, &middle_view);
        for (int repeated = 0; repeated < 2; ++repeated) {
            for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x)
                image[y][x] = (Pixel){noise(), noise(), noise(), noise()};
            if (repeated)
                for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
                    int cx = x < ox ? ox : x >= ox + sw ? ox + sw - 1 : x;
                    int cy = y < oy ? oy : y >= oy + sh ? oy + sh - 1 : y;
                    image[y][x] = image[cy][cx];
                }
            for (int y = 0; y < sh; ++y) for (int x = 0; x < sw; ++x) middle[y][x] = image[y + oy][x + ox];
            ID3D11DeviceContext_UpdateSubresource(ctx, frame, 0, NULL, image, sizeof(image[0]), 0);
            ID3D11DeviceContext_UpdateSubresource(ctx, alone, 0, NULL, middle, sizeof(middle[0]), 0);
            ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &middle_view);
            set_warp(NO_WARP);
            draw_into(old, out, read, ow, oh, want);
            ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &frame_view);
            int compared = 0;
            for (int i = 0; i < 2; ++i) {
                set_crop(i ? IDENTITY : NO_WARP, ox, oy);
                draw_into(new, out, read, ow, oh, got);
                for (int y = 0; y < oh; ++y) for (int x = 0; x < ow; ++x) {
                    int mx = (int)floor((x + .5) * sw / ow), my = (int)floor((y + .5) * sh / oh);
                    int inside = percent == 100 || (mx >= 2 && my >= 2 && mx + 2 < sw && my + 2 < sh);
                    if (!repeated && !inside) continue;
                    ++compared;
                    if (memcmp(&got[y][x], &want[y][x], sizeof(Pixel)) && fail_pixel("crop", percent, x, y, got[y][x], want[y][x]))
                        exit(1);
                }
            }
            printf("D3D11 margin %d%%, %dx%d of %dx%d from %d,%d, margin %s: %d pixels as @3's of the middle alone\n",
                   percent, sw, sh, W, H, ox, oy, repeated ? "the edge repeated" : "random", compared / 2);
        }
        ID3D11ShaderResourceView_Release(middle_view);
        ID3D11Resource_Release(alone);
    }
    set_warp(NO_WARP);
}

/* Turned with a margin, at 100%: a turn of `by` frame pixels to the right
 * shows the margin's texels (drawn), the stretch starting only at the frame's
 * edge; the first person (frame columns 30..37) stays where the frame drew
 * it, a fetch onto it walks past it. */
static void check_margin_turn(ID3D11PixelShader *new, ID3D11Resource *frame, ID3D11Resource *depth,
                              ID3D11Resource *out, ID3D11Resource *read) {
    static Pixel image[H][W], got[H][W];
    static float z[H][W];
    const int sw = 48, sh = 48, ox = (W - sw) / 2, oy = (H - sh) / 2;
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
        image[y][x] = (Pixel){x * 3, y * 4, 0, 255};
        z[y][x] = x >= 30 && x < 38 ? .05f : .5f;
    }
    ID3D11DeviceContext_UpdateSubresource(ctx, frame, 0, NULL, image, sizeof(image[0]), 0);
    ID3D11DeviceContext_UpdateSubresource(ctx, depth, 0, NULL, z, sizeof(z[0]), 0);
    for (int by = 3; by <= 12; by += 9) {
        /* output uv to frame uv: u_f = (u sw + ox + by) / W, v_f = (v sh + oy) / H */
        const float rows[12] = {(float)sw / W, 0, (float)(ox + by) / W, 0, 0, (float)sh / H, (float)oy / H, 0, 0, 0, 1, 0};
        set_crop(rows, ox, oy);
        draw_into(new, out, read, sw, sh, got);
        int stretched = 0;
        for (int y = 0; y < sh; ++y) for (int x = 0; x < sw; ++x) {
            int own = x + ox, fetch = x + ox + by > W - 1 ? W - 1 : x + ox + by;
            int kept = own >= 30 && own < 38, walked = !kept && fetch >= 30 && fetch < 38;
            Pixel p = got[y][x];
            int ok = kept ? p.r == own * 3 && p.g == (y + oy) * 4
                   : walked ? p.r / 3 >= 38 && p.r / 3 <= 40 && p.r % 3 == 0 && p.g == (y + oy) * 4
                   : p.r == fetch * 3 && p.g == (y + oy) * 4;
            stretched += !kept && !walked && x + ox + by > W - 1;
            if (!ok || p.a != 255) {
                fprintf(stderr, "margin turn of %d px at %d,%d: red %d green %d, %s\n", by, x, y, p.r, p.g,
                        kept ? "the first person kept" : walked ? "a walk past the first person" : "a fetch");
                exit(1);
            }
        }
        printf("D3D11 margin turned %d px right: the margin's %d columns drawn, %d pixels stretched at the frame's edge\n",
               by, by < ox ? by : ox, stretched);
        if ((by <= ox) != (stretched == 0)) exit(1);
    }
    set_warp(NO_WARP);
}

/* No margin, turned: @5 draws @4's picture byte for byte (a frame without a
 * margin turns exactly as before), the first person kept and walked past. */
static void check_turned_as_v4(ID3D11PixelShader *v4, ID3D11PixelShader *new, ID3D11Resource *colour,
                               ID3D11Resource *depth, ID3D11Resource *out, ID3D11Resource *read) {
    static Pixel image[H][W], a[H][W], b[H][W];
    static float z[H][W];
    const float shifts[3][12] = {
        {1, 0, 3.f / W, 0, 0, 1, 0, 0, 0, 0, 1, 0},
        {1, 0, -5.f / W, 0, 0, 1, 2.f / H, 0, 0, 0, 1, 0},
        {0.98f, 0.01f, 0.02f, 0, -0.01f, 1.01f, -0.01f, 0, 0.002f, 0, 1, 0},
    };
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
        image[y][x] = (Pixel){noise(), noise(), noise(), 255};
        z[y][x] = (x >= 20 && x < 28) || (y >= 30 && y < 34) ? .05f : .5f;
    }
    ID3D11DeviceContext_UpdateSubresource(ctx, colour, 0, NULL, image, sizeof(image[0]), 0);
    ID3D11DeviceContext_UpdateSubresource(ctx, depth, 0, NULL, z, sizeof(z[0]), 0);
    for (int quarters = 4; quarters <= 6; ++quarters) {
        int width = W * 4 / quarters, height = H * 4 / quarters;
        for (int s = 0; s < 3; ++s) {
            set_warp(shifts[s]);
            draw_into(v4, out, read, width, height, a);
            draw_into(new, out, read, width, height, b);
            for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x)
                if (memcmp(&a[y][x], &b[y][x], sizeof(Pixel)) && fail_pixel("none, turned", quarters * 25, x, y, b[y][x], a[y][x]))
                    exit(1);
        }
    }
    printf("D3D11 present: with no margin, three turns draw @4's picture byte for byte at 100%%, 125%%, 150%%\n");
    set_warp(NO_WARP);
}

/* The gun layer (render-scale@6, frame-warp.md "The gun layer"): row 2's w of
 * srp_frame_warp says where the world picture (t2) holds the world: 0 nowhere,
 * 1 behind the aimed optics' cover (depth 0), 2 behind every first-person
 * pixel. A frame with first-person bands (depth .05) and a cover's columns
 * (depth 0). */
static float gun_depth(int x, int y) {
    return x >= 40 && x < 44 ? 0.f : (x >= 20 && x < 28) || (y >= 30 && y < 34) ? .05f : .5f;
}

static void gun_scene(ID3D11Resource *colour, ID3D11Resource *depth, ID3D11Resource *world, Pixel image[H][W],
                      Pixel behind[H][W]) {
    static float z[H][W];
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
        image[y][x] = (Pixel){noise(), noise(), noise(), 255};
        behind[y][x] = (Pixel){noise(), noise(), noise(), 255};
        z[y][x] = gun_depth(x, y);
    }
    ID3D11DeviceContext_UpdateSubresource(ctx, colour, 0, NULL, image, sizeof(image[0]), 0);
    ID3D11DeviceContext_UpdateSubresource(ctx, depth, 0, NULL, z, sizeof(z[0]), 0);
    ID3D11DeviceContext_UpdateSubresource(ctx, world, 0, NULL, behind, sizeof(behind[0]), 0);
}

static void set_rows(const float rows[12], int ox, int oy, float holds) {
    float with[12];
    memcpy(with, rows, sizeof(with));
    if (ox || oy) {
        with[3] = ox;
        with[7] = oy;
    }
    with[11] = holds;
    set_warp(with);
}

/* With row 2's w clear @6 draws @5's picture byte for byte, a world picture
 * bound at t2 or not: no margin and a margin, never set, the identity and
 * three turns, at 100%, 125% and 150%. */
static void check_gun_clear_as_v5(ID3D11PixelShader *v5, ID3D11PixelShader *new, ID3D11Resource *colour,
                                  ID3D11Resource *depth, ID3D11Resource *world, ID3D11ShaderResourceView *world_view,
                                  ID3D11Resource *out, ID3D11Resource *read) {
    static Pixel image[H][W], behind[H][W], a[H][W], b[H][W];
    gun_scene(colour, depth, world, image, behind);
    static const struct { int ox, oy; } frames[] = {{0, 0}, {8, 4}};
    int compared = 0;
    for (unsigned f = 0; f < 2; ++f) {
        int ox = frames[f].ox, oy = frames[f].oy, sw = W - 2 * ox, sh = H - 2 * oy;
        const float turns[5][12] = {
            {0},
            {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0},
            {(float)sw / W, 0, (float)(ox + 3) / W, 0, 0, (float)sh / H, (float)oy / H, 0, 0, 0, 1, 0},
            {(float)sw / W, 0, (float)(ox - 5) / W, 0, 0, (float)sh / H, (float)(oy + 2) / H, 0, 0, 0, 1, 0},
            {0.98f * sw / W, 0.01f, (float)ox / W + 0.02f, 0, -0.01f, 1.01f * sh / H, (float)oy / H - 0.01f, 0, 0.002f, 0, 1, 0},
        };
        for (int quarters = 4; quarters <= 6; ++quarters) {
            int width = sw * 4 / quarters, height = sh * 4 / quarters;
            for (int t = 0; t < 5; ++t) for (int bound = 0; bound < 2; ++bound) {
                ID3D11ShaderResourceView *t2 = bound ? world_view : NULL;
                ID3D11DeviceContext_PSSetShaderResources(ctx, 2, 1, &t2);
                set_rows(turns[t], ox, oy, 0);
                draw_into(v5, out, read, width, height, a);
                draw_into(new, out, read, width, height, b);
                for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x, ++compared)
                    if (memcmp(&a[y][x], &b[y][x], sizeof(Pixel)) && fail_pixel("gun layer clear", quarters * 25, x, y, b[y][x], a[y][x]))
                        exit(1);
            }
        }
    }
    ID3D11ShaderResourceView *none = NULL;
    ID3D11DeviceContext_PSSetShaderResources(ctx, 2, 1, &none);
    printf("D3D11 gun layer: with row 2's w clear @6 draws @5's picture byte for byte, %d pixels (no margin and a "
           "margin, unturned and turned, 100%% to 150%%, a world picture bound or not)\n", compared);
    set_warp(NO_WARP);
}

/* With row 2's w set and the world picture bound: a turned pixel of the world
 * whose fetch lands on the cover (w 1) or on any first-person pixel (w 2)
 * takes the world picture's texel there; every other pixel is what @6 draws
 * with w clear (the first person kept, a fetch of the world, a walk). A turn
 * of three frame pixels to the right, no margin at 100%, 125%, 150%, and a
 * margin at 100%. */
static void check_gun_world(ID3D11PixelShader *new, ID3D11Resource *colour, ID3D11Resource *depth,
                            ID3D11Resource *world, ID3D11ShaderResourceView *world_view,
                            ID3D11Resource *out, ID3D11Resource *read) {
    static Pixel image[H][W], behind[H][W], a[H][W], b[H][W];
    gun_scene(colour, depth, world, image, behind);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 2, 1, &world_view);
    static const struct { int ox, oy, quarters; } cases[] = {{0, 0, 4}, {0, 0, 5}, {0, 0, 6}, {8, 4, 4}};
    int taken[3] = {0};
    for (unsigned c = 0; c < 4; ++c) {
        int ox = cases[c].ox, oy = cases[c].oy, sw = W - 2 * ox, sh = H - 2 * oy;
        int width = sw * 4 / cases[c].quarters, height = sh * 4 / cases[c].quarters;
        const float shift[12] = {(float)sw / W, 0, (float)(ox + 3) / W, 0, 0, (float)sh / H, (float)oy / H, 0, 0, 0, 1, 0};
        set_rows(shift, ox, oy, 0);
        draw_into(new, out, read, width, height, a);
        for (int holds = 1; holds <= 2; ++holds) {
            set_rows(shift, ox, oy, (float)holds);
            draw_into(new, out, read, width, height, b);
            for (int y = 0; y < height; ++y) for (int x = 0; x < width; ++x) {
                double fx = (x + .5) * sw / width + ox, fy = (y + .5) * sh / height + oy;
                /* a pixel centre on a texel's edge: which texel the shader's floor takes is its rounding's */
                if (fabs(fx - floor(fx + .5)) < 1e-3 || fabs(fy - floor(fy + .5)) < 1e-3) continue;
                int own = (int)floor(fx), row = (int)floor(fy), fetch = (int)floor(fx + 3);
                if (fetch > W - 1) fetch = W - 1;
                float zo = gun_depth(own, row), zf = gun_depth(fetch, row);
                int hidden = zo >= .12f && (holds == 2 ? zf < .12f : zf == 0);
                Pixel want = hidden ? behind[row][fetch] : a[y][x];
                taken[holds] += hidden;
                if (memcmp(&b[y][x], &want, sizeof(Pixel)) &&
                    fail_pixel(hidden ? "gun layer, the world picture taken" : "gun layer, unchanged",
                               cases[c].quarters * 25, x, y, b[y][x], want))
                    exit(1);
            }
        }
    }
    ID3D11ShaderResourceView *none = NULL;
    ID3D11DeviceContext_PSSetShaderResources(ctx, 2, 1, &none);
    printf("D3D11 gun layer: a fetch on the cover takes the world picture (%d pixels, w 1), on any first person "
           "(%d, w 2); every other pixel as with w clear\n", taken[1], taken[2]);
    if (!taken[1] || taken[2] <= taken[1]) exit(1);
    set_warp(NO_WARP);
}

int main(void) {
    OK(D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION,
                         &device, NULL, &ctx));
    static BYTE code[128 * 1024];
    ID3D11VertexShader *vs;
    size_t n = read_shader("quad.dxbc", code, sizeof(code));
    OK(ID3D11Device_CreateVertexShader(device, code, n, NULL, &vs));
    ID3D11PixelShader *ps = packaged_shader("taa.blob");
    ID3D11DeviceContext_VSSetShader(ctx, vs, NULL, 0);
    ID3D11DeviceContext_PSSetShader(ctx, ps, NULL, 0);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    D3D11_VIEWPORT viewport = {0, 0, W, H, 0, 1};
    ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
    D3D11_SAMPLER_DESC sampler = {
        .Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR, .AddressU = D3D11_TEXTURE_ADDRESS_CLAMP,
        .AddressV = D3D11_TEXTURE_ADDRESS_CLAMP, .AddressW = D3D11_TEXTURE_ADDRESS_CLAMP,
    };
    ID3D11SamplerState *linear;
    OK(ID3D11Device_CreateSamplerState(device, &sampler, &linear));
    ID3D11DeviceContext_PSSetSamplers(ctx, 0, 1, &linear);

    struct { float view[16], eye[3]; int frame; } globals = {
        .view = {[0]=1, [5]=1, [10]=1, [15]=1}, .eye = {-1, 1, 1},
    };
    float matrices[56] = {[0]=1, [5]=1, [10]=1, [14]=1, [44]=1, [49]=1, [54]=1};
    ID3D11Buffer *cb[2];
    D3D11_BUFFER_DESC buffer = {.BindFlags = D3D11_BIND_CONSTANT_BUFFER, .ByteWidth = sizeof(globals)};
    OK(ID3D11Device_CreateBuffer(device, &buffer, NULL, &cb[0]));
    buffer.ByteWidth = sizeof(matrices);
    OK(ID3D11Device_CreateBuffer(device, &buffer, NULL, &cb[1]));
    ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb[1], 0, NULL, matrices, 0, 0);
    ID3D11DeviceContext_PSSetConstantBuffers(ctx, 0, 2, cb);

    const DXGI_FORMAT rgba = DXGI_FORMAT_R8G8B8A8_UNORM;
    DXGI_FORMAT formats[] = {DXGI_FORMAT_R32_FLOAT, rgba, rgba, DXGI_FORMAT_R32G32B32A32_FLOAT};
    ID3D11Resource *src[4];
    ID3D11ShaderResourceView *views[4];
    for (int i = 0; i < 4; ++i) {
        src[i] = (ID3D11Resource *)texture(formats[i], D3D11_BIND_SHADER_RESOURCE);
        OK(ID3D11Device_CreateShaderResourceView(device, src[i], NULL, &views[i]));
    }
    ID3D11Resource *out = (ID3D11Resource *)texture(rgba, D3D11_BIND_RENDER_TARGET);
    ID3D11Resource *read = (ID3D11Resource *)texture(rgba, 0);
    ID3D11RenderTargetView *rt;
    OK(ID3D11Device_CreateRenderTargetView(device, out, NULL, &rt));
    ID3D11DeviceContext_OMSetRenderTargets(ctx, 1, &rt, NULL);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 4, views);

    /* A one-pixel strip travels four pixels per frame, then reverses.
     * Test velocity, a zero vector, two marked surfaces at different depths,
     * unmarked three- and one-pixel strips, colour alone and two marked
     * surfaces at equal depth. Check a stationary silhouette and a 0.4
     * pixel wire hit by only three of the eight jitter places. */
    int last = 8, low = 255, high = 0;
    int wire_low = 255, wire_high = 0;
    /* Two warm-up cycles and three measured ones for each jitter scene. */
    int previous[H] = {0}, peak = 0, samples = 0;
    double error = 0;
    int world_peak = 0, world_samples = 0, wire_samples = 0;
    double world_error = 0, wire_error = 0, wire_trail = 0;
    int ramp_peak = 0;
    for (int t = -160; t < 45; ++t) {
        int phase = (t + 160) % 8;
        globals.frame = phase;
        int x0 = 8 + 4 * (t < 16 || t >= 32 ? 0 : t < 24 ? t - 15 : 31 - t);
        if ((t <= 0 && t % 40 == 0) || t == 39 || t == 42 || t == 44) globals.frame |= RESET;
        /* Pan: the previous sample was above and left for the ramp,
         * a quarter pixel left for the branch. */
        globals.view[2] = t < -120 ? -2.f / W : t >= -80 && t < -40 ? -.5f / W : 0;
        globals.view[6] = t < -120 ? 2.f / H : 0;
        if (t >= 42) globals.frame |= CAMERA_ONLY;
        globals.view[11] = t == 43 ? 2 : 0;
        float depth[H][W], motion[H][W][4] = {0};
        Pixel color[H][W];
        if (t < 0) jitter_scene(t, phase, depth, color, motion);
        else for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
            int wire = x == 58 && t < 32 && (t % 8 == 0 || t % 8 == 4 || t % 8 == 5);
            int object = abs(x - x0) <= (y >= 24 && y < 32) || (x >= 48 + (t & 1) && x < 53) || wire;
            if (t >= 39) object = x >= 32 + (t == 40 || t == 43);
            BYTE c = object ? 192 : 64;
            color[y][x] = (Pixel){c, c, c, 255};
            depth[y][x] = object ? 2 : 5;
            if (x < 44 && y >= 40) depth[y][x] = 5;
            if (x < 44 && y >= 16) motion[y][x][2] = y < 24 || y >= 48;
            else motion[y][x][2] = object && !wire;
            if (x == x0 && (y < 8 || (y >= 16 && y < 24) || y >= 48))
                motion[y][x][0] = (float)(x0 - last) / W;
            if (t >= 39 && t < 42) {
                /* The closest history texel is background but the filter
                 * footprint straddles the previous depth boundary. */
                depth[y][x] = object ? 2 : 5;
                motion[y][x][2] = 1;
                motion[y][x][0] = (t == 40 ? 0.6f : -0.6f) / W;
            }
            if (t >= 42) {
                /* The camera moved two metres toward the same surface.
                 * Poison the disabled velocity input with a large vector. */
                depth[y][x] = t == 42 ? 5 : 3;
                motion[y][x][2] = 1;
                motion[y][x][0] = 0.75f;
            }
        }
        /* Two depthless bright marks. Move one, then remove both. */
        if (t == 36 || t == 37) {
            int x = t == 36 ? 20 : 26;
            globals.frame |= (x / 2 | 8 << 5 | 1 << 10) << 3;
            globals.frame |= (20 | 8 << 5 | 1 << 10) << 18;
            color[14][x] = color[14][40] = (Pixel){255, 255, 0, 255};
        }
        ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb[0], 0, NULL, &globals, 0, 0);
        ID3D11DeviceContext_UpdateSubresource(ctx, src[0], 0, NULL, depth, sizeof(depth[0]), 0);
        ID3D11DeviceContext_UpdateSubresource(ctx, src[1], 0, NULL, color, sizeof(color[0]), 0);
        if (t == -160 || !t) ID3D11DeviceContext_CopyResource(ctx, src[2], src[1]);
        ID3D11DeviceContext_UpdateSubresource(ctx, src[3], 0, NULL, motion, sizeof(motion[0]), 0);
        ID3D11DeviceContext_Draw(ctx, 3, 0);
        ID3D11DeviceContext_CopyResource(ctx, src[2], out);
        ID3D11DeviceContext_CopyResource(ctx, read, out);
        D3D11_MAPPED_SUBRESOURCE mapped;
        OK(ID3D11DeviceContext_Map(ctx, read, 0, D3D11_MAP_READ, 0, &mapped));
        if (t >= -144 && t < -120) {
            int mid = 8 + (t + 160);
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + mid * mapped.RowPitch);
            int drift = max(abs(row[mid].r - 128), abs(row[mid].g - 128));
            if (drift > ramp_peak) ramp_peak = drift;
        }
        if (t >= -120 && t < 0) for (int y = 2; y < H - 2; ++y) {
            if (abs(y - 18) < 2 || abs(y - 36) < 2) continue;
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + y * mapped.RowPitch);
            double edge = boundary(y + .5);
            int x = (int)edge;
            if (t >= -104 && t < -80) {
                int jump = abs(row[x].r - previous[y]);
                if (jump > world_peak) world_peak = jump;
                world_error += fabs(row[x].r - (46 + 108 * (edge - x)));
                ++world_samples;
            } else if (t >= -64 && t < -40) {
                /* Total absolute error across the three pixels bracketing
                 * the projected branch, and residual on the vacated side. */
                double centre = edge + (t + 80) * .25;
                for (int i = (int)centre - 1; i <= (int)centre + 1; ++i) {
                    double coverage = fmax(0, fmin(i + 1, centre + .25) - fmax(i, centre - .25));
                    wire_error += fabs(row[i].r - (46 + 108 * coverage));
                }
                wire_trail += fabs(row[(int)centre - 2].r - 46);
                ++wire_samples;
            } else if (t >= -24) {
                int jump = abs(row[x].r - previous[y]);
                if (jump > peak) peak = jump;
                /* Fraction covered along the pixel's horizontal centre line. */
                error += fabs(row[x].r - (46 + 108 * (edge - x)));
                ++samples;
            }
            previous[y] = row[x].r;
        }
        if (t >= 16 && t < 32) for (int y = 4; y < H; y += 8) {
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + y * mapped.RowPitch);
            if (abs(row[last].r - 64) > 1 || row[x0].r < 140) {
                fprintf(stderr, "frame %d row %d: trail %d, strip %d\n", t, y, row[last].r, row[x0].r);
                return 1;
            }
            if (row[58].r < wire_low) wire_low = row[58].r;
            if (row[58].r > wire_high) wire_high = row[58].r;
            if (row[48].r < low) low = row[48].r;
            if (row[48].r > high) high = row[48].r;
        }
        if (t >= 36 && t <= 38) {
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + 14 * mapped.RowPitch);
            for (int x = 20; x <= 40; ++x) {
                int lit = (t == 36 && x == 20) || (t == 37 && x == 26) || (t != 38 && x == 40);
                Pixel p = row[x];
                if (lit ? (p.r != 255 || p.g != 255 || p.b != 0 || p.a != 64) : (abs(p.r - 64) > 1 || p.a == 64)) {
                    fprintf(stderr, "reticle frame %d, x %d: red %d, stamp %d\n", t, x, p.r, p.a);
                    return 1;
                }
            }
        }
        if (t == 38 || t == 40) {
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + 4 * mapped.RowPitch);
            int x = t == 38 ? 58 : 32;
            if (abs(row[x].r - 64) > 1) {
                fprintf(stderr, "wire expiry or fractional reprojection frame %d: red %d\n", t, row[x].r);
                return 1;
            }
        }
        if (t >= 42) {
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + (H / 2) * mapped.RowPitch);
            Pixel p = row[32];
            /* The jittered colour edge still accumulates across the depth
             * change. Reset must return the new edge exactly on frame 44. */
            if (p.a != (t == 42 ? 28 : 24) ||
                (t == 43 ? (p.r <= 70 || p.r >= 192) : p.r != 192)) {
                fprintf(stderr, "camera or reset frame %d: red %d, stamp %d\n", t, p.r, p.a);
                return 1;
            }
        }
        ID3D11DeviceContext_Unmap(ctx, read, 0);
        last = x0;
    }
    printf("D3D11 ramp: peak drift %d\n", ramp_peak);
    if (ramp_peak > 1) return 1;
    printf("D3D11 world: peak jump %d, mean coverage error %.2f, branch error %.2f, trail %.2f\n",
           world_peak, world_error / world_samples, wire_error / wire_samples, wire_trail / wire_samples);
    if (world_peak > 8 || world_error / world_samples > 7.5 ||
        wire_error / wire_samples > 40 || wire_trail / wire_samples > 1) return 1;
    printf("D3D11 diagonal: peak jump %d, mean coverage error %.2f\n", peak, error / samples);
    if (peak > 7 || error / samples > 7.5) return 1;
    /* Pass the last resolve, whose alpha is 24/255, through the actual
     * presentation shader at native, 125% and 150% scene resolution. */
    ID3D11PixelShader *present = packaged_shader("present.blob");
    ID3D11PixelShader *present_old = packaged_shader("present_old.blob");
    buffer.ByteWidth = sizeof(IDENTITY);
    OK(ID3D11Device_CreateBuffer(device, &buffer, NULL, &warp_constants));
    set_warp(NO_WARP);
    ID3D11DeviceContext_PSSetConstantBuffers(ctx, 0, 1, &warp_constants);
    ID3D11Resource *depth = (ID3D11Resource *)texture(DXGI_FORMAT_R32_FLOAT, D3D11_BIND_SHADER_RESOURCE);
    ID3D11ShaderResourceView *depth_view;
    OK(ID3D11Device_CreateShaderResourceView(device, depth, NULL, &depth_view));
    {
        static float z[H][W];
        for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) z[y][x] = x < W / 3 ? .05f : .5f;
        ID3D11DeviceContext_UpdateSubresource(ctx, depth, 0, NULL, z, sizeof(z[0]), 0);
    }
    ID3D11DeviceContext_PSSetShaderResources(ctx, 1, 1, &depth_view);
    ID3D11DeviceContext_PSSetShader(ctx, present, NULL, 0);
    for (int quarters = 4; quarters <= 6; ++quarters) {
        ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &views[2]);
        int width = W * 4 / quarters, height = H * 4 / quarters;
        viewport.Width = width;
        viewport.Height = height;
        ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
        ID3D11DeviceContext_Draw(ctx, 3, 0);
        ID3D11DeviceContext_CopyResource(ctx, read, out);
        D3D11_MAPPED_SUBRESOURCE mapped;
        OK(ID3D11DeviceContext_Map(ctx, read, 0, D3D11_MAP_READ, 0, &mapped));
        for (int y = 0; y < height; ++y) {
            Pixel *row = (Pixel *)((BYTE *)mapped.pData + y * mapped.RowPitch);
            for (int x = 0; x < width; ++x) {
                if (row[x].a != 255 || (x < width/2 && abs(row[x].r - 64) > 1) ||
                    (x > width/2 && abs(row[x].r - 192) > 1)) {
                    fprintf(stderr, "present %d%% at %d,%d: red %d, alpha %d\n",
                            quarters * 25, x, y, row[x].r, row[x].a);
                    return 1;
                }
            }
        }
        ID3D11DeviceContext_Unmap(ctx, read, 0);
        same_as_old(present_old, present, out, read, width, height, "the resolve");
        ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &views[1]);
        check_detail(src[1], out, read, width, height, quarters * 25);
        same_as_old(present_old, present, out, read, width, height, "the detail");
        {
            static Pixel image[H][W];
            for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) image[y][x] = (Pixel){noise(), noise(), noise(), noise()};
            ID3D11DeviceContext_UpdateSubresource(ctx, src[1], 0, NULL, image, sizeof(image[0]), 0);
            same_as_old(present_old, present, out, read, width, height, "noise");
        }
        ID3D11DeviceContext_PSSetShader(ctx, present, NULL, 0);
    }
    printf("D3D11 present: a warp never set and the identity draw @3's picture byte for byte at 100%%, 125%%, 150%%\n");
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &views[1]);
    check_warp(present_old, present, src[1], depth, out, read);
    /* frame warp's margin (render-scale@5): none is @4's turn; one is the frame's middle */
    ID3D11PixelShader *present_v4 = packaged_shader("present_v4.blob");
    check_turned_as_v4(present_v4, present, src[1], depth, out, read);
    check_margin_crop(present_old, present, src[1], views[1], out, read);
    check_margin_turn(present, src[1], depth, out, read);
    /* frame warp's gun layer (render-scale@6): w clear is @5; set, the world picture behind the first person */
    {
        ID3D11PixelShader *present_v5 = packaged_shader("present_v5.blob");
        ID3D11ShaderResourceView *world_view;
        ID3D11Resource *world = picture_texture(W, H, &world_view);
        check_gun_clear_as_v5(present_v5, present, src[1], depth, world, world_view, out, read);
        check_gun_world(present, src[1], depth, world, world_view, out, read);
        ID3D11ShaderResourceView_Release(world_view);
        ID3D11Resource_Release(world);
    }
    printf("D3D11: both directions clear, edge %d..%d, wire %d..%d, camera, reset and present OK\n",
           low, high, wire_low, wire_high);
    return high - low > 48 || low <= 64 || high >= 192 ||
           wire_high - wire_low > 40 || wire_low <= 80 || wire_high >= 192;
}
