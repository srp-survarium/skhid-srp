// Frame warp's gun layer (docs/notes/frame-warp.md, "The gun layer", "The world picture's post-process"):
// the frame's own full-screen post programs (the complex blend, copy_image, the sharpen's encode) drawn a
// second time over the world picture. One triangle over the whole target, vertices 0, 1 and 2 by their
// number alone (no input layout, no vertex buffer), with the outputs every one of those programs takes:
// SV_Position, then TEXCOORD0 (fill_surface's quad's uv: 0 at the target's top left, 1 at its bottom
// right; at a pixel centre ((x + 0.5) / width, (y + 0.5) / height)). Exe patch 425 draws it through its own
// context calls; the bytes the exe carries are frame_layer.sh's build of this file.
struct Output {
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

Output main(uint id : SV_VertexID)
{
    float2 corner = float2((id << 1) & 2, id & 2);
    Output output;
    output.position = float4(corner * float2(2, -2) + float2(-1, 1), 0, 1);
    output.uv = corner;
    return output;
}
