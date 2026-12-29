/* Patch 428. Send every 8-bit grey through the compiled pre-UI and
 * output passes. A second draw represents opaque UI at paper white. */
#define COBJMACROS
#include <d3d11.h>
#include <stdio.h>
#include <stdlib.h>

#define OK(call) do { HRESULT hr = (call); if (FAILED(hr)) { \
    fprintf(stderr, "%s failed (%lx)\n", #call, (long)hr); exit(1); } } while (0)

enum { WIDTH = 256 };
static ID3D11Device *device;
static ID3D11DeviceContext *ctx;

static size_t read_file(const char *path, BYTE *code, size_t room) {
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); exit(1); }
    size_t n = fread(code, 1, room, f);
    if (!n || n == room || ferror(f)) { fprintf(stderr, "cannot read %s\n", path); exit(1); }
    fclose(f);
    return n;
}

static ID3D11PixelShader *program(const char *path) {
    BYTE code[16384];
    size_t size = read_file(path, code, sizeof(code));
    ID3D11PixelShader *ps;
    OK(ID3D11Device_CreatePixelShader(device, code, size, NULL, &ps));
    return ps;
}

static ID3D11Resource *texture(DXGI_FORMAT format, UINT bind) {
    D3D11_TEXTURE2D_DESC desc = {
        .Width = WIDTH, .Height = 1, .MipLevels = 1, .ArraySize = 1, .SampleDesc = {1, 0},
        .Format = format, .BindFlags = bind, .Usage = bind ? D3D11_USAGE_DEFAULT : D3D11_USAGE_STAGING,
        .CPUAccessFlags = bind ? 0 : D3D11_CPU_ACCESS_READ,
    };
    ID3D11Texture2D *t;
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &t));
    return (ID3D11Resource *)t;
}

static void draw(ID3D11PixelShader *ps, ID3D11ShaderResourceView *src, ID3D11RenderTargetView *dst) {
    ID3D11DeviceContext_OMSetRenderTargets(ctx, 1, &dst, NULL);
    ID3D11DeviceContext_PSSetShader(ctx, ps, NULL, 0);
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &src);
    ID3D11DeviceContext_Draw(ctx, 3, 0);
    ID3D11DeviceContext_OMSetRenderTargets(ctx, 0, NULL, NULL);
    src = NULL;
    ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 1, &src);
}

static void check(ID3D11Resource *out, ID3D11Resource *staging, WORD white, unsigned row) {
    D3D11_MAPPED_SUBRESOURCE data;
    ID3D11DeviceContext_CopyResource(ctx, staging, out);
    OK(ID3D11DeviceContext_Map(ctx, staging, 0, D3D11_MAP_READ, 0, &data));
    /* Bit patterns of nonnegative finite binary16 values sort numerically. */
    const WORD *p = data.pData;
    for (int i = 0; i < WIDTH; ++i, p += 4) {
        if ((i ? p[0] <= p[-4] : p[0] != 0) || p[0] > white ||
            (i == WIDTH - 1 && p[0] != white) || p[0] != p[1] || p[1] != p[2] || p[3] != 0x3c00) {
            fprintf(stderr, "ramp %u, code %d, RGB %04x %04x %04x, white %04x\n",
                    row, i, p[0], p[1], p[2], white);
            exit(1);
        }
    }
    ID3D11DeviceContext_Unmap(ctx, staging, 0);
}

int main(void) {
    OK(D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION,
                         &device, NULL, &ctx));
    BYTE code[16384];
    size_t size = read_file("draw_screen.dxbc", code, sizeof(code));
    ID3D11VertexShader *vs;
    OK(ID3D11Device_CreateVertexShader(device, code, size, NULL, &vs));
    ID3D11DeviceContext_VSSetShader(ctx, vs, NULL, 0);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    D3D11_VIEWPORT viewport = {0, 0, WIDTH, 1, 0, 1};
    ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
    ID3D11PixelShader *scene = program("scene.dxbc"), *output = program("output_color.dxbc");
    D3D11_BUFFER_DESC desc = {.BindFlags = D3D11_BIND_CONSTANT_BUFFER, .ByteWidth = 16};
    ID3D11Buffer *cb;
    OK(ID3D11Device_CreateBuffer(device, &desc, NULL, &cb));
    ID3D11DeviceContext_PSSetConstantBuffers(ctx, 0, 1, &cb);

    DXGI_FORMAT fp16 = DXGI_FORMAT_R16G16B16A16_FLOAT;
    ID3D11Resource *input = texture(DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_BIND_SHADER_RESOURCE);
    ID3D11Resource *mid = texture(fp16, D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET);
    ID3D11Resource *out = texture(fp16, D3D11_BIND_RENDER_TARGET), *staging = texture(fp16, 0);
    ID3D11ShaderResourceView *encoded, *expanded;
    ID3D11RenderTargetView *before, *after;
    OK(ID3D11Device_CreateShaderResourceView(device, input, NULL, &encoded));
    OK(ID3D11Device_CreateShaderResourceView(device, mid, NULL, &expanded));
    OK(ID3D11Device_CreateRenderTargetView(device, mid, NULL, &before));
    OK(ID3D11Device_CreateRenderTargetView(device, out, NULL, &after));
    UINT ramp[WIDTH];
    for (int i = 0; i < WIDTH; ++i) ramp[i] = 0xff000000u | (0x010101u * i);
    ID3D11DeviceContext_UpdateSubresource(ctx, input, 0, NULL, ramp, sizeof(ramp), 0);
    /* Constants in scRGB units and expected UI and scene whites in FP16. */
    static const struct { float levels[4]; WORD ui, peak; } cases[] = {
        {{1, 1, 0, 0}, 0x3c00, 0x3c00},                 /* SDR after a move */
        {{3.75f, 3.75f, 0, 0}, 0x4380, 0x4380},        /* 300 / 300 nits */
        {{3.75f, 3.7625f, 3.f/1024, 1024.f/3}, 0x4380, 0x4386}, /* 300 / 301 */
        {{3.75f, 5.625f, 0.5f, 2}, 0x4380, 0x45a0},    /* 300 / 450 */
        {{2.5f, 5, 1, 1}, 0x4100, 0x4500},             /* 200 / 400 */
        {{2.5f, 12.5f, 1, 1}, 0x4100, 0x4a40},         /* 200 / 1000 */
    };
    for (unsigned i = 0; i < sizeof(cases) / sizeof(*cases); ++i) {
        ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb, 0, NULL, cases[i].levels, 0, 0);
        draw(scene, encoded, before);
        draw(output, expanded, after);
        check(out, staging, cases[i].peak, 2*i);
        draw(output, encoded, after);
        check(out, staging, cases[i].ui, 2*i+1);
    }
    puts("ok  256 distinct grey codes, scene peak and UI white on all six displays");
    return 0;
}
