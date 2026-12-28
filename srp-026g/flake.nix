{
  description = "SRP — Survarium Restoration Project: server-side reimplementation (Rust)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      system = "x86_64-linux";

      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };

      # Nightly toolchain: stable will not build what forces it, all in the
      # game's code: `#![feature(core_float_math)]` (crates/ragdoll,
      # client-patches/rust/patches, client-patches/research_arena),
      # `#![feature(linkage)]` (client-patches/arena_rt), and link_026g.py's
      # own `core` (`-Zforce-unstable-if-unmarked`) with its stub of
      # `#![feature(compiler_builtins)]`. The servers' crates use none.
      # Pinned by date: nightly-2026-08-15 (rustc 1.99.0-nightly d453bdd8f,
      # LLVM 23.1.0). It has the fix of rust-lang/rust#159035, an LLVM
      # load-combining miscompile of enum tags (out-of-bounds reads; LLVM fix
      # #159106 merged 489aa105d, the -1 None-tag revert #159047 merged
      # 31e4b8481), first in nightly-2026-07-12; nightly-2026-05-30 (rustc 6368fd52c, committed 2026-05-29)
      # before it segfaulted a bot test. 07-12 itself (LLVM 22.1.8) gave
      # bots::breach's plan another answer on a second identical call in
      # release only (debug, the old nightly and 08-15, 10-15, 11-15 agree;
      # AddressSanitizer clean): not taken. Move the date on only with the
      # exactness goldens checked against the old one.
      rust = pkgs.rust-bin.nightly."2026-08-15".default.override {
        extensions = [ "rust-src" "rustfmt" "clippy" "rust-analyzer" ];
        # The Rust exe patches (client-patches/rust) are tested and linted for
        # the game's i686, never the host's x86_64 (rust_patches.md). The
        # players' Windows programs (client/bugtrap, client/updater,
        # client-voice) are built for i686-pc-windows-msvc.
        targets = [ "i686-unknown-linux-gnu" "i686-pc-windows-msvc" ];
      };

      # The players' Windows programs (client/bugtrap, client/updater) are
      # built with Microsoft's C runtime, linked in statically (libcmt,
      # libvcruntime, libucrt), as a Rust program built on Windows with
      # `+crt-static` is. These are those libraries and the import libraries
      # Rust's standard library names, 32-bit, from the Visual Studio 2022
      # build tools and the Windows 11 SDK, fetched from Microsoft by `xwin`
      # at pinned versions (its --accept-license: Microsoft's terms for the
      # build tools). The output hash pins the bytes: a different download
      # fails the build. Nothing of the SDK's headers or tools is kept.
      msvcLibs = pkgs.stdenvNoCC.mkDerivation {
        name = "msvc-crt-14.44.17.14-sdk-10.0.26100-x86-libs";
        nativeBuildInputs = [ pkgs.xwin ];
        SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
        outputHashMode = "recursive";
        outputHashAlgo = "sha256";
        outputHash = "sha256-6zcZRikmlQJDIIfxHqC4jgBkvJcPxvr089AfDjoEElQ=";
        # (This file has CRLF line ends; bash takes none.)
        buildCommand = builtins.replaceStrings [ "\r" ] [ "" ] (''
          xwin --accept-license --log-level warn --http-retry 3 --timeout 600s \
            --arch x86 --variant desktop \
            --crt-version 14.44.17.14 --sdk-version 10.0.26100 \
            --cache-dir "$TMPDIR/cache" splat --output "$TMPDIR/splat"
          mkdir -p "$out/lib/x86"
          # Each library with the other spellings of its name xwin links to it.
          for lib in libcmt libvcruntime oldnames libucrt \
                     kernel32 ntdll userenv ws2_32 dbghelp advapi32 uuid; do
            for dir in crt/lib/x86 sdk/lib/ucrt/x86 sdk/lib/um/x86; do
              find "$TMPDIR/splat/$dir" -maxdepth 1 -iname "$lib.lib" \
                -exec cp -P -t "$out/lib/x86" {} +
            done
          done
        '');
      };

      # NASM 2.16.03 for the exe patches' arena (client-patches/link_026g.py
      # links it from source at every build, the release's too): NASM 3
      # assembles `jmp near` to a label as a two-byte short jump, so the
      # arena's bytes come from 2.16.
      nasm216 = pkgs.nasm.overrideAttrs (old: {
        version = "2.16.03";
        src = pkgs.fetchurl {
          url = "https://www.nasm.us/pub/nasm/releasebuilds/2.16.03/nasm-2.16.03.tar.xz";
          hash = "sha256-FBKhx2C70F2wJrbA0WV6/9ZjHNCmPN229zzG1KphYUg=";
        };
        patches = [ ];
      });

      # skhid_voice.dll (client-voice/src, built by client-voice/build.sh): in-match
      # voice chat, beside survarium.exe. libopus as the DLL has it: floating
      # point (opus 1.6.1's fixed-point build for x86 does not link: its
      # SSE4.1 SILK functions are missing), no custom modes, a static
      # library; the same build for the loopback test on Linux.
      opusForVoice = opus: opus.overrideAttrs (old: {
        mesonFlags = (old.mesonFlags or [ ]) ++ [ "-Dcustom-modes=false" ];
      });
      mingw32 = pkgs.pkgsCross.mingw32;
      # This file's CRLF line ends, out of the shell snippets.
      noCR = builtins.replaceStrings [ "\r" ] [ "" ];
      voiceOpusWin = (opusForVoice mingw32.libopus).overrideAttrs (old: {
        mesonFlags = old.mesonFlags ++ [ "-Ddefault_library=static" ];
        NIX_CFLAGS_COMPILE = (old.NIX_CFLAGS_COMPILE or "") + " -mstackrealign -D__USE_MINGW_ANSI_STDIO=0 -D_CRTIMP=";
      });
      # speexdsp's preprocessor (the DLL's automatic gain and noise
      # suppression, as 0.69's voice_recorder has them): floating point, its
      # own FFT (smallft; nixpkgs' FFTW is GPL), the same build for the tests.
      speexForVoice = speexdsp: speexdsp.override { withFftw3 = false; };
      voiceSpeexWin = (speexForVoice mingw32.speexdsp).overrideAttrs (old: {
        configureFlags = (old.configureFlags or [ ]) ++ [ "--disable-shared" "--enable-static" ];
        # No stderr warnings (the static CRT's stdio is not mingw's), and
        # sin, cos and floor stay calls of their own: GCC would make them
        # sincos and floorf, which Microsoft's 32-bit CRT does not export.
        NIX_CFLAGS_COMPILE = (old.NIX_CFLAGS_COMPILE or "") + " -mstackrealign -D__USE_MINGW_ANSI_STDIO=0 -D_CRTIMP= -DDISABLE_WARNINGS -DDISABLE_NOTIFICATIONS -fno-builtin-sin -fno-builtin-cos -fno-builtin-floor";
      });
      # GCC's COFF objects use the same C ABI as Rust's MSVC target. Keep
      # Opus and speexdsp static, align calls from the game's four-byte stack,
      # use the standard C stdio names, and strip their automatic DLL export
      # directives.
      voiceOpusMsvc = pkgs.stdenvNoCC.mkDerivation {
        name = "skhid-voice-opus-msvc";
        nativeBuildInputs = [ pkgs.llvm mingw32.stdenv.cc ];
        buildCommand = noCR ''
          mkdir -p $out/lib
          llvm-objcopy -R .drectve ${voiceOpusWin}/lib/libopus.a $out/lib/opus.lib
          llvm-objcopy -R .drectve ${voiceSpeexWin}/lib/libspeexdsp.a $out/lib/speexdsp.lib
          cp $(${mingw32.stdenv.cc.targetPrefix}gcc -print-libgcc-file-name) $out/lib/gcc.lib
        '';
      };

      # Its smoke test for Windows or Wine (client-voice/smoke_voice.c).
      skhidVoiceSmoke = mingw32.stdenv.mkDerivation {
        pname = "skhid-voice-smoke";
        version = "1";
        src = ./client-voice;
        buildInputs = [ mingw32.windows.mcfgthreads ];
        dontConfigure = true;
        buildPhase = noCR ''
          $CC -std=c99 -O2 -Wall -Wno-cast-function-type -o smoke_voice.exe smoke_voice.c \
            -static -static-libgcc -Wl,--as-needed -lws2_32
        '';
        installPhase = noCR ''
          mkdir -p $out
          cp smoke_voice.exe $out/
        '';
      };

      # The portable Rust core has no registry dependencies. This hermetic
      # check runs the same tests as cargo test -p skhid-voice, plus builds
      # the WAV listening tool; the real relay test lives in match-server.
      skhidTorrent = import ../client/updater/torrent-dll { inherit pkgs; };

      voiceLoopback = pkgs.stdenv.mkDerivation {
        name = "skhid-voice-loopback";
        src = ./client-voice;
        nativeBuildInputs = [ rust ];
        buildInputs = [ (opusForVoice pkgs.libopus) (speexForVoice pkgs.speexdsp) ];
        dontConfigure = true;
        buildPhase = noCR ''
          rustc --edition=2024 --test src/lib.rs -l opus -l speexdsp -o test_voice
          ./test_voice >test_voice.log
          cat test_voice.log
          rustc --edition=2024 --crate-name skhid_voice --crate-type rlib src/lib.rs -l opus -l speexdsp -o libskhid_voice.rlib
          rustc --edition=2024 src/bin/radio_demo.rs --extern skhid_voice=libskhid_voice.rlib -L . -l opus -l speexdsp -o radio_demo
        '';
        installPhase = noCR ''
          mkdir -p $out
          cp test_voice.log radio_demo $out/
        '';
      };
    in
    {
      packages.${system} = {
        voice-opus = voiceOpusMsvc;
        skhid-voice-smoke = skhidVoiceSmoke;
        # skhid_torrent.dll (beside updater_skhid.exe: its BitTorrent) and
        # skhid-dht (the release puts its DHT item with it):
        # client/updater/torrent-dll.
        skhid-torrent-dll = skhidTorrent.dll;
        skhid-dht = skhidTorrent.dht;
      };

      checks.${system}.voice-loopback = voiceLoopback;

      devShells.${system}.default = pkgs.mkShell {
        name = "srp";

        nativeBuildInputs = [
          pkgs.pkg-config
        ];

        buildInputs = [
          rust
          pkgs.openssl
          pkgs.libopus
          (speexForVoice pkgs.speexdsp)
          # Used by scripts/dev-bootstrap.sh to run the servers in tmux windows.
          pkgs.tmux
          # llvm-rc (the Windows programs' version and icon resources) and
          # llvm-readobj (client/bugtrap/tests/check_abi.py).
          pkgs.llvm
          # The exe patches (client-patches/*.py; release/build-zip runs
          # them here): Python, and for the arena gcc (-m32) and GNU ld, the
          # shell's own, and NASM 2.16 (above).
          pkgs.python3
          nasm216
          # crates/ao-bake traces on the graphics card: glslc compiles its
          # program, and the Vulkan loader is linked (its path is in the
          # binary, so that it also runs outside this shell).
          pkgs.shaderc
          pkgs.vulkan-loader
          # The compile cache shared by every worktree (RUSTC_WRAPPER below);
          # `sccache --show-stats` shows its hits.
          pkgs.sccache
        ];

        # The `openssl` crate defaults to vendoring (compiling OpenSSL from
        # source). Use the system (Nix) OpenSSL via pkg-config instead so the
        # dev shell stays hermetic and fast.
        env = {
          OPENSSL_NO_VENDOR = "1";
          PKG_CONFIG_PATH = "${pkgs.openssl.dev}/lib/pkgconfig:${pkgs.libopus.dev}/lib/pkgconfig";
          # Where client/bugtrap and client/updater link the C runtime from.
          SKHID_MSVC_LIB = "${msvcLibs}/lib/x86";
          # srp_offline.exe's C (bundled SQLite: servers/srp/build-offline.sh),
          # compiled to COFF by mingw's GCC and linked as the MSVC target's, as
          # the voice DLL's libopus is.
          SKHID_MINGW32_CC = "${mingw32.stdenv.cc}/bin/i686-w64-mingw32-gcc";
          VOICE_OPUS_LIB_DIR = "${voiceOpusMsvc}/lib";
          # `cargo test --target i686-unknown-linux-gnu` in client-patches/rust
          # links its test binaries against 32-bit glibc with this.
          CARGO_TARGET_I686_UNKNOWN_LINUX_GNU_LINKER = "${pkgs.pkgsi686Linux.stdenv.cc}/bin/cc";
          # Every worktree has its own target folder. sccache keeps one cache
          # for all of them (~/.cache/sccache), so each dependency crate is
          # compiled once and a new worktree's first build reuses it. The
          # workspace's own crates build incrementally, which sccache passes
          # through uncached. Capped at 30 GB, oldest entries dropped first.
          RUSTC_WRAPPER = "${pkgs.sccache}/bin/sccache";
          SCCACHE_CACHE_SIZE = "30G";
        };
      };
    };
}
