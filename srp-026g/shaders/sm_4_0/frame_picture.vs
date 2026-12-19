// Frame warp's pictures between frames (docs/notes/frame-warp.md, "Pictures
// between frames"): one triangle over the whole target, vertices 0, 1 and 2
// by their number alone (no input layout, no vertex buffer), each with its
// texture coordinate, for present.ps: its input as the screen image's quad
// gives it (TEXCOORD0 then SV_Position), the output's pixel centres at
// ((x + 0.5) / width, (y + 0.5) / height). Exe patch 420 draws it through
// its own context calls; the bytes the exe carries are frame_picture.sh's
// build of this file.
struct Output {
    float2 uv : TEXCOORD0;
    float4 position : SV_Position;
};

Output main(uint id : SV_VertexID)
{
    float2 corner = float2((id << 1) & 2, id & 2);
    Output output;
    output.uv = corner;
    output.position = float4(corner * float2(2, -2) + float2(-1, 1), 0, 1);
    return output;
}
