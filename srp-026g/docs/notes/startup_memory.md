# Startup resource arenas on Wine

The 0.26g client can report “Not enough memory to run Vostok Engine v1.0”
when a fixed-address reservation fails. Physical RAM and page-file totals
alone cannot diagnose this dialog. A separate Wine 11.8 player log reaches
D3D11 renderer initialization and then aborts inside Wine's create_view.
The startup traces here cover an earlier stage.

## Wine 11.23 WoW64

With the released revision 78, Wine 11.23 Staging reported a 2 GiB free
region at 0x7fff0000. The game split it between its two resource pools.
VirtualAlloc accepted the first reservation, then refused the adjacent
second reservation ending at 0xffff0000. The engine freed the first
reservation. Its page-file fallback selected the same upper boundary a
second time, then took the fatal branch at 0xE9BA2. With the same 768 MiB
resource minimum, a 2048 MiB maximum reproduced the dialog and 2047 MiB
allowed startup. Those maximums were diagnostic inputs.

Wine marks the range beginning at 0xfffe0000 blocked for large-address-aware
WoW64 programs. The game's queried range overlaps it by 64 KiB.
[Wine 11.23 virtual memory initialization](https://github.com/wine-mirror/wine/blob/wine-11.23/dlls/ntdll/unix/virtual.c#L3589-L3596)

## Client change

Patch 267 checks the candidate at 0xE9FE8, after the free-region iterator
has advanced to the next range and before it records the descriptor.
When a candidate ends at 0xffff0000 on a system with 64 KiB allocation
granularity, the hook asks VirtualAlloc to reserve its last block without
committing it. If that succeeds, it releases the reservation and reports
the original size. Otherwise it removes that block from the candidate and
applies the engine's minimum eligible-region size to the remainder.
The native engine still calculates pool sizes, allocates the arenas, and
handles genuine allocation failures. The probe runs during startup.

Stock 0.26g SHA-256 is
`ac33d9937015c2299bf62cc6b127cb308b48a3475b30fff2ddd65479ae3bf153`.
The free-region filler is 0xE9F60. Its counting pass at 0xE9EA0 reserves
descriptor capacity, so omitting a candidate during filling is safe.
0xE8430 selects regions and allocates them. 0xE8C10 copies the resource
descriptors back only after success. The outer allocator at 0xE9580 calls
it first at 0xE9AAF and again at 0xE9B91 on the page-file fallback.

`tools/check startup-memory` tests the linked hook in Unicorn against
the stock filler, with accepted and refused reservations, a candidate
reduced to exactly the minimum, a discarded candidate, unaffected ranges,
and preservation of cursor, stack and SSE state. The private local runs
are under `private/wine-startup-20261201`.

## Earlier Wine 9 experiment

A 32-bit Wine 9.0 prefix also reached 0xE9BA2 after both native allocation
calls failed. An earlier experimental patch retried smaller resource
budgets after the second failure. Its allocation-only evidence did not
identify the address-space boundary in that prefix. Wine 9 compatibility
remains unverified by the current change.
