/* Exercise the packaged pixel shader through D3D11. Feed the RGBA8 result
 * back as history, just like the game's CopyResource before post-processing. */
#define COBJMACROS
#include <d3d11.h>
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
    for (int t = 0; t < 45; ++t) {
        globals.frame = t % 8;
        int x0 = 8 + 4 * (t < 16 || t >= 32 ? 0 : t < 24 ? t - 15 : 31 - t);
        if (t == 0 || t == 39 || t == 42 || t == 44) globals.frame |= RESET;
        if (t >= 42) globals.frame |= CAMERA_ONLY;
        globals.view[11] = t == 43 ? 2 : 0;
        float depth[H][W], motion[H][W][4] = {0};
        Pixel color[H][W];
        for (int y = 0; y < H; ++y) for (int x = 0; x < W; ++x) {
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
        ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb[0], 0, NULL, &globals, 0, 0);
        ID3D11DeviceContext_UpdateSubresource(ctx, src[0], 0, NULL, depth, sizeof(depth[0]), 0);
        ID3D11DeviceContext_UpdateSubresource(ctx, src[1], 0, NULL, color, sizeof(color[0]), 0);
        if (!t) ID3D11DeviceContext_CopyResource(ctx, src[2], src[1]);
        ID3D11DeviceContext_UpdateSubresource(ctx, src[3], 0, NULL, motion, sizeof(motion[0]), 0);
        ID3D11DeviceContext_Draw(ctx, 3, 0);
        ID3D11DeviceContext_CopyResource(ctx, src[2], out);
        ID3D11DeviceContext_CopyResource(ctx, read, out);
        D3D11_MAPPED_SUBRESOURCE mapped;
        OK(ID3D11DeviceContext_Map(ctx, read, 0, D3D11_MAP_READ, 0, &mapped));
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
    /* Pass the last resolve, whose alpha is 24/255, through the actual
     * presentation shader at native, 125% and 150% scene resolution. */
    ID3D11DeviceContext_PSSetShader(ctx, packaged_shader("present.blob"), NULL, 0);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &views[2]);
    for (int quarters = 4; quarters <= 6; ++quarters) {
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
    }
    printf("D3D11: both directions clear, edge %d..%d, wire %d..%d, camera, reset and present OK\n",
           low, high, wire_low, wire_high);
    return high - low > 48 || low <= 64 || high >= 192 ||
           wire_high - wire_low > 40 || wire_low <= 80 || wire_high >= 192;
}
