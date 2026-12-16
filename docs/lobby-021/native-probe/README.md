# Native inventory study

This is an isolated, local rendering test. Copy this folder into a fresh
scratch directory before running the commands below. The two programs read
supplied movies and write PNGs locally. The browser comparison uses radio
buttons to select Rust-rendered states. The reproduction needs Rust 2024,
Cargo, a linker, Python 3 and the Cargo.lock dependencies.

Use a separate local checkout of https://github.com/hatemosphere/vostok-rs
at f1f3c6baad207e78ba41bcc02f40c725dbdf1aff. The adapter verifies its three
source hashes before using their line ranges. It extracts the CPU drawing
paths without the game archive, parallel Bevy tasks, Bevy image upload
or upstream test modules. zune-jpeg decodes JPEG inputs. No checkout file
is modified. Use the original local movies identified by inputs.sha256.
The file names there are labels. Set the shell variables to actual paths.
Only the original 0.21d lobby is needed for the card demo.

```sh
python3 prepare.py "$vostok_checkout"
cargo build --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
target/debug/native-probe "$lobby_021d"
python3 preview.py
```

Open rust-inventory.html. Use the arrow keys to change a focused radio
selection. On the tested Linux host the experiment produced the SHA-256
in frames.sha256. CPU and library variations may affect rasterisation.
The program verifies that the pressed and selected bindings match and
the alternate style leaves the interior alone.

For the additional reference scan pass all four movie paths in order.

```sh
target/debug/scan "$lobby_021d" "$lobby_local" "$esc_021d" "$esc_local" > actual.log
diff -u expected.txt actual.log
```

The scan prints one line per found symbol. Its first column is the movie
index from 0 to 3. It tests the reader's known dependencies and draws
the initial frame. The Settings control in the fourth movie has two
unresolved morph shapes. The remaining symbols can still omit effects
or children that ActionScript would add. The UI fixtures are illustrative.
Keep the movies and the rendered artwork in the private review folder.
