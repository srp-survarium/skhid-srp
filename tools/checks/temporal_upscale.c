/* Run the 0.26g temporal upscaler for two jitter cycles with a
 * moving strip at constant depth and no object velocity (#4464). */
#define COBJMACROS
#include <d3d11.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define OK(call) do { HRESULT hr = (call); if (FAILED(hr)) { \
    fprintf(stderr, "%s failed (%lx)\n", #call, (long)hr); exit(1); } } while (0)

enum { W = 97, H = 65 };
typedef struct {
    ID3D11Resource *resource;
    ID3D11ShaderResourceView *input;
    ID3D11RenderTargetView *output;
} Image;

static ID3D11Device *device;
static ID3D11DeviceContext *ctx;

static size_t read_file(const char *path, BYTE *code, size_t room) {
    FILE *f = fopen(path, "rb");
    if (!f) { perror(path); exit(1); }
    size_t n = fread(code, 1, room, f);
    if (n == room || ferror(f)) { fprintf(stderr, "cannot read %s\n", path); exit(1); }
    fclose(f);
    return n;
}

static ID3D11PixelShader *program(const char *path) {
    BYTE code[32768];
    size_t size = read_file(path, code, sizeof(code));
    /* No include records in temporal_upscale.ps. */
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

static ID3D11Buffer *constants(UINT slot, UINT size, const void *initial) {
    D3D11_BUFFER_DESC desc = {.BindFlags = D3D11_BIND_CONSTANT_BUFFER, .ByteWidth = size};
    D3D11_SUBRESOURCE_DATA data = {.pSysMem = initial};
    ID3D11Buffer *cb;
    OK(ID3D11Device_CreateBuffer(device, &desc, &data, &cb));
    ID3D11DeviceContext_PSSetConstantBuffers(ctx, slot, 1, &cb);
    return cb;
}

static int test(int w, int h, int colour) {
    /* The red component moves exactly as in the grey control. With
     * colour enabled, the two sides have nearly identical luma. */
    UINT bg = colour ? 0xff866b12 : 0xff121212;
    UINT fg = colour ? 0xff1212ed : 0xffededed;
    const float jitter[] = {0, -.25f, .25f, -.375f, .125f, -.125f, .375f, -.4375f};
    const UINT input = D3D11_BIND_SHADER_RESOURCE;
    const UINT both = input | D3D11_BIND_RENDER_TARGET;
    const DXGI_FORMAT fmt = DXGI_FORMAT_R8G8B8A8_UNORM;
    Image z = image(w, h, DXGI_FORMAT_R32_FLOAT, input);
    Image rgb = image(w, h, fmt, input);
    Image motion = image(w, h, DXGI_FORMAT_R16G16B16A16_FLOAT, input);
    Image frames[] = {image(W, H, fmt, both), image(W, H, fmt, both)};
    Image staging = image(W, H, fmt, 0);
    float depth[W * H];
    static const UINT64 still[W * H] = {0};
    for (int i = 0; i < w * h; ++i) depth[i] = 4;
    ID3D11DeviceContext_UpdateSubresource(ctx, z.resource, 0, NULL, depth, w * sizeof(float), 0);
    ID3D11DeviceContext_UpdateSubresource(ctx, motion.resource, 0, NULL, still, w * sizeof(UINT64), 0);
    ID3D11DeviceContext_ClearRenderTargetView(ctx, frames[1].output, (float[4]){0});

    struct { float view[16], eye[3]; UINT frame; } globals = {
        {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}, {-(float)W / H, 1, 1}, 0
    };
    ID3D11Buffer *cb = constants(0, sizeof(globals), &globals);
    int peak = 0, weakest = 255;
    double squared = 0;
    for (int f = 0; f < 16; ++f) {
        UINT pixels[W * H];
        double centre = .15 * W + f * 3.5;
        for (int i = 0; i < w * h; ++i) {
            double x = (i % w + .5 - jitter[f & 7]) * W / w;
            pixels[i] = fabs(x - centre) < 1.56 ? fg : bg;
        }
        ID3D11DeviceContext_UpdateSubresource(ctx, rgb.resource, 0, NULL, pixels, w * sizeof(UINT), 0);
        globals.frame = f ? f & 7 : 1u << 16;
        ID3D11DeviceContext_UpdateSubresource(ctx, (ID3D11Resource *)cb, 0, NULL, &globals, 0, 0);
        ID3D11ShaderResourceView *src[] = {z.input, rgb.input, frames[1 - (f & 1)].input, motion.input};
        Image dest = frames[f & 1];
        ID3D11DeviceContext_PSSetShaderResources(ctx, 0, 4, src);
        ID3D11DeviceContext_OMSetRenderTargets(ctx, 1, &dest.output, NULL);
        ID3D11DeviceContext_Draw(ctx, 3, 0);
        ID3D11DeviceContext_OMSetRenderTargets(ctx, 0, NULL, NULL);
        if (f < 8) continue;
        ID3D11DeviceContext_CopyResource(ctx, staging.resource, dest.resource);
        D3D11_MAPPED_SUBRESOURCE data;
        OK(ID3D11DeviceContext_Map(ctx, staging.resource, 0, D3D11_MAP_READ, 0, &data));
        for (int y = 0; y < H; ++y) {
            BYTE *row = (BYTE *)data.pData + data.RowPitch * y;
            for (int x = 0; x < W; ++x) {
                int red = row[4 * x];
                double overlap = fmin(x + 1, centre + 1.56) - fmax(x, centre - 1.56);
                double delta = red - (18 + 219 * fmax(0, overlap));
                squared += delta * delta;
                if (x + .5 < centre - 1.56 - 1.8) peak = max(peak, abs(red - 18));
                if (fabs(x + .5 - centre) < .5) weakest = min(weakest, red);
                if (row[4 * x + 3] != 26) { fprintf(stderr, "wrong surface code\n"); exit(1); }
            }
        }
        ID3D11DeviceContext_Unmap(ctx, staging.resource, 0);
    }
    double rms = sqrt(squared / (8 * W * H));
    printf("%d x %d %s, peak trail %d, weakest centre %d, coverage RMS %.2f\n", w, h,
           colour ? "red on teal" : "grey", peak, weakest, rms);
    /* At 85% the trail can sit close to the moving strip. Include those
     * pixels in the error against the area covered by the strip. */
    return peak > 2 || weakest < 200 || rms > 14;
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
    D3D11_VIEWPORT viewport = {0, 0, W, H, 0, 1};
    ID3D11DeviceContext_RSSetViewports(ctx, 1, &viewport);
    D3D11_SAMPLER_DESC sampler = {
        .Filter = D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        .AddressU = D3D11_TEXTURE_ADDRESS_WRAP, .AddressV = D3D11_TEXTURE_ADDRESS_WRAP,
        .AddressW = D3D11_TEXTURE_ADDRESS_WRAP, .MaxAnisotropy = 1,
        .ComparisonFunc = D3D11_COMPARISON_NEVER, .MaxLOD = D3D11_FLOAT32_MAX,
    };
    ID3D11SamplerState *linear;
    OK(ID3D11Device_CreateSamplerState(device, &sampler, &linear));
    ID3D11DeviceContext_PSSetSamplers(ctx, 0, 1, &linear);
    float camera[56] = {
        (float)H / W, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, -.1f, 0, 0, 1, 0,
        [44] = 1, [49] = 1, [54] = 1,
    };
    constants(1, sizeof(camera), camera);
    ID3D11DeviceContext_PSSetShader(ctx, program("upscale.blob"), NULL, 0);
    int failures = 0;
    for (int colour = 0; colour <= 1; ++colour) {
        failures += test(64, 44, colour);
        failures += test(82, 56, colour);
    }
    return failures != 0;
}
