/* Exercise the packaged pixel shader through D3D11. Feed the RGBA8 result
 * back as history, just like the game's CopyResource before post-processing. */
#define COBJMACROS
#include <d3d11.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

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

typedef struct { float view[16], eye[3]; int frame; } Globals;

/* Change just one lit texel on the first frame. When the mark disappears,
 * every pixel must agree, including taps away from the old centre. */
static void check_reticle_history(ID3D11Resource **src, ID3D11Resource *out,
                                   ID3D11Resource *read, ID3D11Buffer *constants) {
    Globals globals = {.view = {[0]=1, [5]=1, [10]=1, [15]=1}, .eye = {-1, 1, 1}};
    static float depth[H][W], motion[H][W][4];
    static Pixel image[H][W], history[2][H][W], after[2][H][W];
    enum Scene { PAN, DIAGONAL, MESH, SECOND, BORDER, UNLIT };
    for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) depth[y][x] = 5;
    ID3D11DeviceContext_UpdateSubresource(ctx, src[0], 0, NULL, depth, sizeof(depth[0]), 0);
    for (int scene = PAN; scene <= UNLIT; ++scene) for (int phase = 0; phase < 8; ++phase) {
        const int mx = scene == BORDER ? 0 : W / 2, my = H / 2;
        const int mesh = scene == MESH || scene == SECOND;
        const float dx = (phase - 3.5f) * .13f;
        for (int pass = 0; pass < 2; ++pass) {
            globals.view[3] = pass && !mesh ? 10 * dx / W : 0;
            globals.view[7] = pass && scene == DIAGONAL ? 5 * .75f / H : 0;
            for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
                motion[y][x][2] = mesh;
                motion[y][x][0] = pass && mesh ? dx / W : 0;
                motion[y][x][1] = pass && mesh ? .375f / H : 0;
            }
            ID3D11DeviceContext_UpdateSubresource(ctx, src[3], 0, NULL, motion, sizeof(motion[0]), 0);
            for (int side = 0; side < 2; ++side) {
                int bounds = (mx / 2 | 16 << 5 | 1 << 10) << 3;
                if (scene == SECOND) bounds = (17 | 16 << 5 | 2 << 10) << 18;
                if (scene == UNLIT && !side) bounds = 0;
                globals.frame = pass ? phase : RESET | bounds | ((phase + 7) & 7);
                for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
                    BYTE v = !pass ? 114 : scene == PAN ? ((x+y)%2 ? 92 : 164) : 65+(x%3)*55;
                    image[y][x] = (Pixel){v, v, v, 255};
                }
                if (!pass && scene != UNLIT)
                    image[my][mx] = side ? (Pixel){255,42,42,255} : (Pixel){42,255,42,255};
                ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)constants, 0, NULL, &globals, 0, 0);
                ID3D11DeviceContext_UpdateSubresource(ctx, src[1], 0, NULL, image, sizeof(image[0]), 0);
                ID3D11DeviceContext_UpdateSubresource(ctx, src[2], 0, NULL, pass ? history[side] : image, sizeof(image[0]), 0);
                ID3D11DeviceContext_Draw(ctx, 3, 0);
                ID3D11DeviceContext_CopyResource(ctx, read, out);
                D3D11_MAPPED_SUBRESOURCE map;
                OK(ID3D11DeviceContext_Map(ctx, read, 0, D3D11_MAP_READ, 0, &map));
                Pixel (*result)[W] = pass ? after[side] : history[side];
                for (int y = 0; y < H; ++y)
                    memcpy(result[y], (BYTE *)map.pData + y * map.RowPitch, sizeof(result[y]));
                ID3D11DeviceContext_Unmap(ctx, read, 0);
            }
            for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
                Pixel a = pass ? after[0][y][x] : history[0][y][x];
                Pixel b = pass ? after[1][y][x] : history[1][y][x];
                const int mark = !pass && scene != UNLIT && x == mx && y == my;
                if (mark ? (a.g != 255 || b.r != 255 || a.a != 64 || b.a != 64)
                         : memcmp(&a, &b, sizeof(a)) != 0) {
                    fprintf(stderr, "reticle scene %d phase %d pass %d at %d,%d\n", scene, phase, pass, x, y);
                    exit(1);
                }
            }
        }
    }
    puts("D3D11 reticle history: six scenes, eight phases OK");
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

    Globals globals = {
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

    check_reticle_history(src, out, read, cb[0]);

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
    ID3D11DeviceContext_PSSetShader(ctx, packaged_shader("present.blob"), NULL, 0);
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
        ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &views[1]);
        check_detail(src[1], out, read, width, height, quarters * 25);
    }
    printf("D3D11: both directions clear, edge %d..%d, wire %d..%d, camera, reset and present OK\n",
           low, high, wire_low, wire_high);
    return high - low > 48 || low <= 64 || high >= 192 ||
           wire_high - wire_low > 40 || wire_low <= 80 || wire_high >= 192;
}
