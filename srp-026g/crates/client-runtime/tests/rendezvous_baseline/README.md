# Frozen rendezvous baseline

Copied from the working production C adapter on 2026-11-03, immediately after
the Rust peer/crypto cutovers and before writing the Rust rendezvous owner.
These files are test references, never linked into the production arena:

| File | SHA256 |
|---|---|
| `peer_prediction_runtime_026g.c` | `40987495deda514ac31bb47eaba653e0112268c0ddf876a833a5d44283061b6c` |
| `peer_prediction_runtime_026g.h` | `913ab5b1ca2a6a94d4bb53dcc21bb4baa83e83050ade44b0a84186615603aa87` |
| `peer_prediction_026g.h` | `38ccd166f39831f962841f37977b8f37c39fbf802db259d2ddbb6fd86aac1992` |

Do not update the frozen runtime to agree with Rust. Investigate mismatches and
record any intentional behavior change separately. `oracle.c` includes that
runtime unchanged, supplies independent OpenSSL HMAC and controlled platform
results, then serializes phase, login request sequence, hello/challenge bytes,
control replay state, endpoint timestamps, credits, crypto call counts and sends.
The test compares every snapshot and emitted control byte, not just a final hash.

The oracle executes the original TLS mailbox publication/consumption, connect,
disconnect, pump and control routines. Its Ready/reset harness constructs the
same state directly: it does **not** dereference the game's 32-bit client pointer
layout in a 64-bit host process. It does not test native lifecycle hooks, thread
contention, callbacks, socket implementations, RNG, or AES. Decryption yields the
fixture's supplied plaintext (or fails); peer admission reports identity
replacement/refresh. The separate peer C/OpenSSL comparison and Rust integration
tests cover the peer machine. Native/Wine crypto gates cover actual CNG.

Run under `nix develop ./srp-026g`, with cwd `srp-026g`:

```sh
cargo test --locked -p client-runtime rendezvous -- --nocapture
cargo test --locked -p client-runtime --target i686-unknown-linux-gnu rendezvous -- --nocapture
```

Both use a host C oracle with explicitly sized protocol fields. The second
executes Rust as i686; neither is a native game ABI check. `check.py peer`
archives inputs and runs both targets plus clippy, requiring both peer and
rendezvous oracle markers. `check.py arena` separately runs the actual
freestanding rendezvous code through a generated cdecl entry with Python HMAC
and explicitly unauthenticated plaintext fixtures.
