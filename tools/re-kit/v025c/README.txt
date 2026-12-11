Survarium v0.25c x86 reverse-engineering reference

identity.json identifies the executable read: game/binaries/x86/survarium.exe of
the 0.25c installer (build 1550, Survarium.iso -> installer.sup, which has no
certificate block), x86-BCJ decoded (the .sup's binaries are BCJ-filtered).
Preferred-image VAs (image base 0x10000, as 0.26g's).

functions.tsv: va, status, name, evidence.
  reviewed: a name assigned from the inspected body against 0.26g's function of
            the same name (tools/re-kit/v026g): the same strings, offsets and
            constant handles; not a PDB name.
These are analysis labels for reading the donor's renderer (the Vector Laboratory
and Cologne (v0.25) ports, docs/notes/vector-cologne-v025.md), not addresses any
client patch calls.
