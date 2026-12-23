/* Runs shader programs on a Direct3D 11 device: draw.exe <cases> <answers>
 *
 * Reads what src/bin/archive/device.rs writes, in the same order, and writes the bits the card gives. A vertex
 * program runs for one point, whose outputs stream out into a buffer. A pixel program draws one triangle over
 * 2 x 2 pixels, after the programs that show what the card made of its inputs. */
#define COBJMACROS
#include <d3d11.h>
#include <d3dcompiler.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { SIDE = 2, MOST = 128 };

static ID3D11Device *device;
static ID3D11DeviceContext *ctx;
static pD3DCompile compile;
static const uint32_t *next, *end;
static FILE *answers;

static void fail(const char *what, long code) {
    fprintf(stderr, "%s (%lx)\n", what, code);
    exit(1);
}

/* Creating an object with a case's own numbers may be refused: that is the case's answer. All else must work. */
#define OK(call) do { HRESULT hr_ = (call); if (FAILED(hr_)) fail(#call, hr_); } while (0)

static uint32_t word(void) {
    if (next == end) fail("the file of cases ends too early", 0);
    return *next++;
}

static const uint32_t *words(size_t count) {
    const uint32_t *all = next;
    if ((size_t)(end - next) < count) fail("the file of cases ends too early", 0);
    next += count;
    return all;
}

typedef struct { const char *data; uint32_t size; } Bytes;

static Bytes bytes(void) {
    uint32_t size = word();
    return (Bytes){(const char *)words(size / 4 + 1), size};
}

static void answer(const void *data, size_t count) {
    if (fwrite(data, 4, count, answers) != count) fail("cannot write the answers", 0);
}

static Bytes compiled(Bytes source, const char *model) {
    ID3DBlob *code = NULL, *errors = NULL;
    HRESULT hr = compile(source.data, source.size, NULL, NULL, NULL, "main", model, 0, 0, &code, &errors);
    if (FAILED(hr)) {
        fprintf(stderr, "%s\n%s\n", source.data, errors ? (char *)ID3D10Blob_GetBufferPointer(errors) : "");
        fail("a program of our own does not compile", hr);
    }
    return (Bytes){ID3D10Blob_GetBufferPointer(code), ID3D10Blob_GetBufferSize(code)};
}

static ID3D11Buffer *buffer(const void *data, UINT size, UINT bind, D3D11_USAGE usage) {
    D3D11_BUFFER_DESC desc = {.ByteWidth = size, .BindFlags = bind, .Usage = usage,
                              .CPUAccessFlags = usage == D3D11_USAGE_STAGING ? D3D11_CPU_ACCESS_READ : 0};
    D3D11_SUBRESOURCE_DATA from = {.pSysMem = data};
    ID3D11Buffer *made;
    OK(ID3D11Device_CreateBuffer(device, &desc, data ? &from : NULL, &made));
    return made;
}

/* Everything a program reads, for both stages. */
static void bind_resources(BOOL vertex) {
    uint32_t blocks = word();
    while (blocks--) {
        uint32_t slot = word(), count = word();
        ID3D11Buffer *made = buffer(words(count), count * 4, D3D11_BIND_CONSTANT_BUFFER, D3D11_USAGE_DEFAULT);
        if (vertex) ID3D11DeviceContext_VSSetConstantBuffers(ctx, slot, 1, &made);
        else ID3D11DeviceContext_PSSetConstantBuffers(ctx, slot, 1, &made);
        ID3D11Buffer_Release(made);
    }

    uint32_t textures = word();
    while (textures--) {
        enum { BUFFER, FLAT, LAYERS, VOLUME, CUBE };
        uint32_t slot = word(), kind = word(), depths = word(), levels = word(), extent[3] = {0};
        DXGI_FORMAT format = depths ? DXGI_FORMAT_R16_UNORM : DXGI_FORMAT_R32G32B32A32_FLOAT;
        D3D11_SUBRESOURCE_DATA from[MOST] = {0};
        void *kept[MOST] = {0};
        for (uint32_t level = 0; level < levels; ++level) {
            const uint32_t *size = words(3);
            uint32_t width = size[0], height = size[1], depth = size[2], texels = width * height * depth;
            if (level == 0) memcpy(extent, size, sizeof(extent));
            const uint32_t *stored = words(texels * 4);
            uint32_t texel = depths ? 2 : 16;
            BYTE *data = kept[level] = malloc((size_t)texels * texel);
            for (uint32_t n = 0; n < texels; ++n) {
                uint16_t depth16 = (uint16_t)stored[4 * n];
                memcpy(data + n * texel, depths ? (const void *)&depth16 : &stored[4 * n], texel);
            }
            uint32_t parts = kind == VOLUME ? 1 : depth;
            for (uint32_t part = 0; part < parts; ++part) {
                from[part * levels + level] = (D3D11_SUBRESOURCE_DATA){
                    .pSysMem = data + part * width * height * texel,
                    .SysMemPitch = width * texel, .SysMemSlicePitch = width * height * texel};
            }
        }
        ID3D11Resource *made;
        if (kind == BUFFER) {
            made = (ID3D11Resource *)buffer(from[0].pSysMem, extent[0] * 16, D3D11_BIND_SHADER_RESOURCE, D3D11_USAGE_DEFAULT);
        } else if (kind == VOLUME) {
            D3D11_TEXTURE3D_DESC desc = {extent[0], extent[1], extent[2], levels, format, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE, 0, 0};
            OK(ID3D11Device_CreateTexture3D(device, &desc, from, (ID3D11Texture3D **)&made));
        } else {
            D3D11_TEXTURE2D_DESC desc = {extent[0], extent[1], levels, extent[2], format, {1, 0}, D3D11_USAGE_DEFAULT,
                                         D3D11_BIND_SHADER_RESOURCE, 0, kind == CUBE ? D3D11_RESOURCE_MISC_TEXTURECUBE : 0};
            OK(ID3D11Device_CreateTexture2D(device, &desc, from, (ID3D11Texture2D **)&made));
        }
        D3D11_SHADER_RESOURCE_VIEW_DESC seen = {.Format = format};
        switch (kind) {
        case BUFFER:
            seen.ViewDimension = D3D11_SRV_DIMENSION_BUFFER;
            seen.Buffer.NumElements = extent[0];
            break;
        case FLAT:
            seen.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2D;
            seen.Texture2D.MipLevels = levels;
            break;
        case LAYERS:
            seen.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE2DARRAY;
            seen.Texture2DArray.MipLevels = levels;
            seen.Texture2DArray.ArraySize = extent[2];
            break;
        case VOLUME:
            seen.ViewDimension = D3D11_SRV_DIMENSION_TEXTURE3D;
            seen.Texture3D.MipLevels = levels;
            break;
        case CUBE:
            seen.ViewDimension = D3D11_SRV_DIMENSION_TEXTURECUBE;
            seen.TextureCube.MipLevels = levels;
            break;
        default:
            fail("an unknown kind of texture", kind);
        }
        ID3D11ShaderResourceView *view;
        OK(ID3D11Device_CreateShaderResourceView(device, made, &seen, &view));
        if (vertex) ID3D11DeviceContext_VSSetShaderResources(ctx, slot, 1, &view);
        else ID3D11DeviceContext_PSSetShaderResources(ctx, slot, 1, &view);
        ID3D11ShaderResourceView_Release(view);
        ID3D11Resource_Release(made);
        for (uint32_t level = 0; level < levels; ++level) free(kept[level]);
    }

    uint32_t samplers = word();
    while (samplers--) {
        uint32_t slot = word(), compares = word(), linear = word();
        const uint32_t *address = words(3), *border = words(4);
        D3D11_SAMPLER_DESC desc = {
            .Filter = compares ? (linear ? D3D11_FILTER_COMPARISON_MIN_MAG_MIP_LINEAR : D3D11_FILTER_COMPARISON_MIN_MAG_MIP_POINT)
                               : (linear ? D3D11_FILTER_MIN_MAG_MIP_LINEAR : D3D11_FILTER_MIN_MAG_MIP_POINT),
            .AddressU = address[0], .AddressV = address[1], .AddressW = address[2],
            .ComparisonFunc = compares ? D3D11_COMPARISON_LESS_EQUAL : D3D11_COMPARISON_NEVER,
            .MaxAnisotropy = 1, .MaxLOD = D3D11_FLOAT32_MAX};
        memcpy(desc.BorderColor, border, sizeof(desc.BorderColor));
        ID3D11SamplerState *made;
        OK(ID3D11Device_CreateSamplerState(device, &desc, &made));
        if (vertex) ID3D11DeviceContext_VSSetSamplers(ctx, slot, 1, &made);
        else ID3D11DeviceContext_PSSetSamplers(ctx, slot, 1, &made);
        ID3D11SamplerState_Release(made);
    }
}

/* The vertices and how `code` reads them. */
static void bind_vertices(Bytes code, uint32_t vertices) {
    D3D11_INPUT_ELEMENT_DESC layout[MOST];
    uint32_t count = word();
    if (count > MOST) fail("too many inputs", count);
    for (uint32_t n = 0; n < count; ++n) {
        static const DXGI_FORMAT formats[] = {
            DXGI_FORMAT_UNKNOWN, DXGI_FORMAT_R32G32B32A32_UINT, DXGI_FORMAT_R32G32B32A32_SINT, DXGI_FORMAT_R32G32B32A32_FLOAT};
        Bytes name = bytes();
        uint32_t index = word(), kind = word();
        layout[n] = (D3D11_INPUT_ELEMENT_DESC){name.data, index, formats[kind & 3], 0, n * 16, D3D11_INPUT_PER_VERTEX_DATA, 0};
    }
    const uint32_t *data = words((size_t)vertices * count * 4);
    ID3D11InputLayout *made = NULL;
    ID3D11Buffer *given = NULL;
    UINT stride = count * 16, offset = 0;
    if (count) {
        OK(ID3D11Device_CreateInputLayout(device, layout, count, code.data, code.size, &made));
        given = buffer(data, vertices * stride, D3D11_BIND_VERTEX_BUFFER, D3D11_USAGE_DEFAULT);
    }
    ID3D11DeviceContext_IASetInputLayout(ctx, made);
    ID3D11DeviceContext_IASetVertexBuffers(ctx, 0, 1, &given, &stride, &offset);
    if (made) ID3D11InputLayout_Release(made);
    if (given) ID3D11Buffer_Release(given);
}

static void run_vertex(Bytes code) {
    D3D11_SO_DECLARATION_ENTRY outputs[MOST];
    uint32_t count = word();
    UINT size = 0;
    if (count > MOST) fail("too many outputs", count);
    for (uint32_t n = 0; n < count; ++n) {
        Bytes name = bytes();
        uint32_t index = word(), width = word();
        outputs[n] = (D3D11_SO_DECLARATION_ENTRY){0, name.data, index, 0, (BYTE)width, 0};
        size += width * 4;
    }
    bind_vertices(code, 1);
    bind_resources(TRUE);

    ID3D11VertexShader *program;
    ID3D11GeometryShader *stream;
    HRESULT hr = ID3D11Device_CreateVertexShader(device, code.data, code.size, NULL, &program);
    if (SUCCEEDED(hr)) hr = ID3D11Device_CreateGeometryShaderWithStreamOutput(
        device, code.data, code.size, outputs, count, &size, 1, D3D11_SO_NO_RASTERIZED_STREAM, NULL, &stream);
    uint32_t refused = FAILED(hr) ? (uint32_t)hr : 0;
    answer(&refused, 1);
    if (refused) return;
    ID3D11Buffer *out = buffer(NULL, size, D3D11_BIND_STREAM_OUTPUT, D3D11_USAGE_DEFAULT);
    ID3D11Buffer *read = buffer(NULL, size, 0, D3D11_USAGE_STAGING);
    UINT start = 0;
    ID3D11DeviceContext_VSSetShader(ctx, program, NULL, 0);
    ID3D11DeviceContext_GSSetShader(ctx, stream, NULL, 0);
    ID3D11DeviceContext_SOSetTargets(ctx, 1, &out, &start);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_POINTLIST);
    ID3D11DeviceContext_Draw(ctx, 1, 0);
    ID3D11DeviceContext_CopyResource(ctx, (ID3D11Resource *)read, (ID3D11Resource *)out);
    D3D11_MAPPED_SUBRESOURCE mapped;
    OK(ID3D11DeviceContext_Map(ctx, (ID3D11Resource *)read, 0, D3D11_MAP_READ, 0, &mapped));
    answer(mapped.pData, size / 4);
    ID3D11DeviceContext_Unmap(ctx, (ID3D11Resource *)read, 0);
    ID3D11Buffer_Release(read);
    ID3D11Buffer_Release(out);
    ID3D11GeometryShader_Release(stream);
    ID3D11VertexShader_Release(program);
}

static ID3D11Texture2D *picture(DXGI_FORMAT format, UINT bind) {
    D3D11_TEXTURE2D_DESC desc = {SIDE, SIDE, 1, 1, format, {1, 0}, bind ? D3D11_USAGE_DEFAULT : D3D11_USAGE_STAGING,
                                 bind, bind ? 0 : D3D11_CPU_ACCESS_READ, 0};
    ID3D11Texture2D *made;
    OK(ID3D11Device_CreateTexture2D(device, &desc, NULL, &made));
    return made;
}

static void answer_picture(ID3D11Texture2D *from, DXGI_FORMAT format, size_t texel_words) {
    ID3D11Texture2D *read = picture(format, 0);
    ID3D11DeviceContext_CopyResource(ctx, (ID3D11Resource *)read, (ID3D11Resource *)from);
    D3D11_MAPPED_SUBRESOURCE mapped;
    OK(ID3D11DeviceContext_Map(ctx, (ID3D11Resource *)read, 0, D3D11_MAP_READ, 0, &mapped));
    for (int y = 0; y < SIDE; ++y) answer((BYTE *)mapped.pData + y * mapped.RowPitch, SIDE * texel_words);
    ID3D11DeviceContext_Unmap(ctx, (ID3D11Resource *)read, 0);
    ID3D11Texture2D_Release(read);
}

/* Draws the triangle with `program` and writes the targets and the depth. */
static void draw(ID3D11PixelShader *program, uint32_t targets, BOOL depth) {
    static const float untouched[4] = {-12345, -12345, -12345, -12345};
    ID3D11Texture2D *colour[D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT], *depths = picture(DXGI_FORMAT_D32_FLOAT, D3D11_BIND_DEPTH_STENCIL);
    ID3D11RenderTargetView *views[D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT] = {0};
    ID3D11DepthStencilView *depth_view;
    OK(ID3D11Device_CreateDepthStencilView(device, (ID3D11Resource *)depths, NULL, &depth_view));
    ID3D11DeviceContext_ClearDepthStencilView(ctx, depth_view, D3D11_CLEAR_DEPTH, 1, 0);
    for (uint32_t n = 0; n < targets; ++n) {
        colour[n] = picture(DXGI_FORMAT_R32G32B32A32_FLOAT, D3D11_BIND_RENDER_TARGET);
        OK(ID3D11Device_CreateRenderTargetView(device, (ID3D11Resource *)colour[n], NULL, &views[n]));
        ID3D11DeviceContext_ClearRenderTargetView(ctx, views[n], untouched);
    }
    ID3D11DeviceContext_OMSetRenderTargets(ctx, D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT, views, depth_view);
    ID3D11DeviceContext_PSSetShader(ctx, program, NULL, 0);
    ID3D11DeviceContext_Draw(ctx, 3, 0);
    ID3D11DeviceContext_OMSetRenderTargets(ctx, 0, NULL, NULL);
    for (uint32_t n = 0; n < targets; ++n) {
        answer_picture(colour[n], DXGI_FORMAT_R32G32B32A32_FLOAT, 4);
        ID3D11RenderTargetView_Release(views[n]);
        ID3D11Texture2D_Release(colour[n]);
    }
    if (depth) answer_picture(depths, DXGI_FORMAT_D32_FLOAT, 1);
    ID3D11DepthStencilView_Release(depth_view);
    ID3D11Texture2D_Release(depths);
}

static void run_pixel(Bytes code) {
    Bytes feeder = compiled(bytes(), "vs_4_0"), shown[MOST];
    uint32_t inputs = word();
    if (inputs > MOST) fail("too many inputs", inputs);
    for (uint32_t n = 0; n < inputs; ++n) shown[n] = compiled(bytes(), "ps_4_0");
    uint32_t targets = word(), depth = word();
    if (targets > D3D11_SIMULTANEOUS_RENDER_TARGET_COUNT) fail("too many targets", targets);
    bind_vertices(feeder, 3);
    bind_resources(FALSE);

    ID3D11VertexShader *corners;
    OK(ID3D11Device_CreateVertexShader(device, feeder.data, feeder.size, NULL, &corners));
    ID3D11DeviceContext_VSSetShader(ctx, corners, NULL, 0);
    ID3D11DeviceContext_IASetPrimitiveTopology(ctx, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    ID3D11PixelShader *program;
    HRESULT hr = ID3D11Device_CreatePixelShader(device, code.data, code.size, NULL, &program);
    uint32_t refused = FAILED(hr) ? (uint32_t)hr : 0;
    answer(&refused, 1);
    if (!refused) {
        for (uint32_t n = 0; n < inputs; ++n) {
            ID3D11PixelShader *shower;
            OK(ID3D11Device_CreatePixelShader(device, shown[n].data, shown[n].size, NULL, &shower));
            draw(shower, 1, FALSE);
            ID3D11PixelShader_Release(shower);
        }
        draw(program, targets, depth);
        ID3D11PixelShader_Release(program);
    }
    ID3D11VertexShader_Release(corners);
}

int main(int argc, char **argv) {
    if (argc != 3) fail("draw.exe <cases> <answers>", 0);
    FILE *cases = fopen(argv[1], "rb");
    if (!cases || fseek(cases, 0, SEEK_END)) fail("cannot open the cases", 0);
    long size = ftell(cases);
    rewind(cases);
    uint32_t *all = malloc(size);
    if (!all || fread(all, 1, size, cases) != (size_t)size) fail("cannot read the cases", 0);
    fclose(cases);
    next = all;
    end = all + size / 4;
    answers = fopen(argv[2], "wb");
    if (!answers) fail("cannot open the answers", 0);

    HMODULE compiler = LoadLibraryA("d3dcompiler_43.dll");
    compile = compiler ? (pD3DCompile)(void *)GetProcAddress(compiler, "D3DCompile") : NULL;
    if (!compile) fail("no d3dcompiler_43.dll", GetLastError());
    OK(D3D11CreateDevice(NULL, D3D_DRIVER_TYPE_HARDWARE, NULL, 0, NULL, 0, D3D11_SDK_VERSION, &device, NULL, &ctx));

    D3D11_RASTERIZER_DESC sides = {.FillMode = D3D11_FILL_SOLID, .CullMode = D3D11_CULL_NONE, .DepthClipEnable = TRUE};
    ID3D11RasterizerState *both_sides;
    OK(ID3D11Device_CreateRasterizerState(device, &sides, &both_sides));
    D3D11_DEPTH_STENCIL_DESC any = {.DepthEnable = TRUE, .DepthWriteMask = D3D11_DEPTH_WRITE_MASK_ALL, .DepthFunc = D3D11_COMPARISON_ALWAYS};
    ID3D11DepthStencilState *any_depth;
    OK(ID3D11Device_CreateDepthStencilState(device, &any, &any_depth));

    unsigned count = 0;
    for (; next != end; ++count) {
        ID3D11DeviceContext_ClearState(ctx);
        ID3D11DeviceContext_RSSetState(ctx, both_sides);
        ID3D11DeviceContext_OMSetDepthStencilState(ctx, any_depth, 0);
        D3D11_VIEWPORT all_pixels = {0, 0, SIDE, SIDE, 0, 1};
        ID3D11DeviceContext_RSSetViewports(ctx, 1, &all_pixels);
        BOOL vertex = word();
        Bytes code = bytes();
        if (vertex) run_vertex(code); else run_pixel(code);
    }
    if (fclose(answers)) fail("cannot write the answers", 0);
    printf("%u programs drawn\n", count);
    return 0;
}
