/* Check the packaged SM4 depth and trace passes on a software D3D11
 * device. The last columns and rows need to survive six reductions. */
#define COBJMACROS
#include <d3d11.h>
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
    /* No include records for these five families. */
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
    return 0;
}
