// Frame warp's layers (docs/notes/frame-warp.md, "Layers"): one triangle over
// the whole target, vertices 0, 1 and 2 by their number alone (no input
// layout, no vertex buffer). Exe patch 420 draws it through its own context
// calls; the bytes the exe carries are frame_layer.sh's build of this file.
float4 main(uint id : SV_VertexID) : SV_Position
{
    float2 corner = float2((id << 1) & 2, id & 2);
    return float4(corner * float2(2, -2) + float2(-1, 1), 0, 1);
}
