# Temporary P2P migration oracle

The machine and header are byte-for-byte copies of the in-progress native C
implementation on 2026-11-03 (the files were untracked, so HEAD is not its source).

- `peer_prediction_026g.c`: SHA256 `afc924102f44e7e24d5482537f5e07ef2308ff61f9b263ce216387029e1a6229`
- `peer_prediction_026g.h`: SHA256 `38ccd166f39831f962841f37977b8f37c39fbf802db259d2ddbb6fd86aac1992`

Do not update the oracle to follow the Rust implementation. An intentional
behavior change must be reviewed separately from this compatibility port.
`oracle.c` only drives the frozen API, serializes its relevant state and provides
real OpenSSL HMAC with provider-failure injection. It ignores dead union/array
bytes, not live state. Rust compares results, crypto call counts, identity,
floor/rate time/credit, sequence, ordered hints and exact encoded bytes after
every event. Tests require `cc` and OpenSSL from `nix develop`; no network, game
installation or engine execution is involved. Retire this duplicate once the
migration's acceptance and retirement gates are satisfied.
