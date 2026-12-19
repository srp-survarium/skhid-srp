////////////////////////////////////////////////////////////////////////////
//	Per-bone weights of the skinned meshes: two tables indexed by the bone
//	index, blended by the vertex's bone weights (TEXCOORD7 of the output)
////////////////////////////////////////////////////////////////////////////

#ifndef SHADERS_SM_4_0_BONE_WEIGHTS_H_INCLUDED
#define SHADERS_SM_4_0_BONE_WEIGHTS_H_INCLUDED

// Shipped as `static float`: fxc keeps the tables in two indexable temps and every vertex stores
// all 160 values before reading its bones'. Skhid's pack skinned-vertex compiles them `static const`
// (/D SRP_CONST_BONE_TABLES=1): the same values in the program's immediate constant buffer.
#ifdef SRP_CONST_BONE_TABLES
#	define BONE_WEIGHTS_TABLE	static const float
#else
#	define BONE_WEIGHTS_TABLE	static float
#endif

BONE_WEIGHTS_TABLE bone_weights_x[80] =
{
	0.f, 0.55f, 0.f, 0.f, 0.35f, 0.35f, 0.5f, 0.25f, 0.125f, 0.125f,
	0.01f, 0.01f, 0.25f, 0.125f, 0.125f, 0.01f, 0.01f, 0.6f, 0.65f, 0.7f,
	0.7f, 0.7f, 0.5f, 0.f, 0.5f, 0.25f, 0.4f, 0.1f, 0.05f, 0.05f,
	0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f,
	0.05f, 0.05f, 0.05f, 0.05f, 0.7f, 0.7f, 0.7f, 0.7f, 0.5f, 0.5f,
	0.4f, 0.25f, 0.05f, 0.1f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f,
	0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.05f, 0.f,
	0.f, 0.f, 0.f, 0.f, 0.f, 0.f, 0.f, 0.f, 0.f, 0.f
};

BONE_WEIGHTS_TABLE bone_weights_y[80] =
{
	0.805f, 0.255f, 0.805f, 0.805f, 0.455f, 0.455f, 0.305f, 0.555f, 0.68f, 0.68f,
	0.795f, 0.795f, 0.555f, 0.68f, 0.68f, 0.795f, 0.795f, 0.205f, 0.155f, 0.105f,
	0.055f, 0.105f, 0.255f, 0.805f, 0.255f, 0.09f, 0.145f, 0.035f, 0.005f, 0.005f,
	0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f,
	0.005f, 0.005f, 0.005f, 0.005f, 0.105f, 0.105f, 0.105f, 0.105f, 0.255f, 0.255f,
	0.145f, 0.09f, 0.005f, 0.035f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f,
	0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.005f, 0.805f,
	0.805f, 0.805f, 0.805f, 0.805f, 0.805f, 0.805f, 0.805f, 0.805f, 0.805f, 0.805f
};

#endif // #ifndef SHADERS_SM_4_0_BONE_WEIGHTS_H_INCLUDED
