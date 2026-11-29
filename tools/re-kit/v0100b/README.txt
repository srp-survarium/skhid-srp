Survarium v0.100b (build 802) executable labels

The 0.10b-0.11c builds have PDBs (srp-survarium/vostok-versions, release binary-evidence); these
names are read from 0.100b's own survarium.pdb with ../common/pdb-procs. The executable: 12 235 264
bytes, sha256 6cde21fac0fc508c140814c83d8a9d0158c0bff8f99c322cd7454c3d3103f737, image base 0x10000
(it has relocations; DllCharacteristics 0x8000, no dynamic base), .text at RVA 0x1000 = file offset
0x400 (file offset = VA - 0x10C00), .rdata at RVA 0x7E4000 = file offset 0x7E3200.

Files (tab-separated, one header line; va is a preferred-image VA)
  functions.tsv    va, status, name             status pdb: named by the build's own PDB.
  abi.tsv          va, name, source, ret_cleanup, result   (columns as in ../v026g/README.txt)
  abi_inputs.tsv   va, name, location, role, basis

The effect_compiler calls of effect_ssao_accumulation::compile pop their own stack arguments
(LTCG; ret_cleanup); set_texture also takes EAX. srp-0100b/client-patches/ao-contact checks the
compile with these counts in Unicorn.
