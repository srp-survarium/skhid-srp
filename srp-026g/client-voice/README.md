# Voice client

`skhid_voice.dll` is Rust. It handles Opus, the UDP voice connection, WinMM
capture/playback, the microphone's noise suppression and automatic gain (speexdsp's
preprocessor, as 0.69), per-speaker jitter buffers, mutes and the retail radio effect, and
the options' microphone test (`src/mic_test.rs`: 10 s recorded through a transmission's path
and played back, in a match or with none; `docs/notes/voice-chat.md`, "Microphone test"), and the
options' Microphone list (`src/microphone.rs`: WinMM's capture devices by their endpoint IDs, named
whole through MMDevice; "Microphone" in the same note). An utterance is on one of three channels,
by the push-to-talk key held (`sv_ptt`; "Two keys" and "A key to all" in the same note): the
nearby voice, the team radio or the radio to all. The nearby voice's gains in the two ears are the
game's: patch 66 asks its sound engine for each speaker's and tells them, with which of the
speaker's radio calls are heard (`sv_hear`: none, its calls to all, or those and its team radio); the DLL
only plays each utterance by its channel. Every speaker is brought to one loudness
(`receiver::Leveller`), and the mix is held under full scale by a limiter that
turns it down (`receiver::Master`), and a frame that did not come is played from the next
frame's copy of it (Opus' in-band FEC; "Steadier sound" in the same note).
The arena patch loads its optional interface from `crates/voice-abi`; missing or
incompatible DLLs leave voice disabled.

Build the 32-bit Windows DLL with the same pinned Rust compiler and static
Microsoft C runtime as BugTrap:

```sh
nix develop ./srp-026g -c bash srp-026g/client-voice/build.sh
```

The result is `srp-026g/target-voice/i686-pc-windows-msvc/release/skhid_voice.dll`.
The build checks its exports against the shared ABI and refuses non-system DLL
imports. Opus and speexdsp are static; their COFF archives and GCC integer/stack
helpers are prepared by the pinned Nix `voice-opus` package. No GNU runtime DLL is required.
`/Brepro`, trimmed paths and no PDB make the DLL reproducible.

Portable tests and the real server relay loopback:

```sh
nix develop ./srp-026g -c bash -c 'cd srp-026g; cargo test -p skhid-voice; cargo test -p match-server voice'
```

`nix build ./srp-026g#skhid-voice-smoke` builds the independent C ABI probe.
Run its `smoke_voice.exe` under Windows or Wine with the DLL path as its argument.
It exercises start/stop, settings, roster, mute and PTT session boundaries over a
local UDP peer, and the microphone test's start and stops with no match and in one.
Audio-device availability is reported separately; `full` after the DLL's path also
runs a whole microphone test (it opens the default microphone and plays on the
default device). The real game still needs two clients and a microphone to check
capture, playback and controls.

To listen to the codec/jitter/radio path without hardware, use a PCM 16-bit mono
16 kHz WAV:

```sh
nix develop ./srp-026g -c bash -c 'cd srp-026g; cargo run -p skhid-voice --bin radio_demo -- input.wav output.wav far'
```

The radio's lead-in, tail and static samples come from the hash-checked retail
recordings named by `make_radio_sounds.py`. That script regenerates
`src/sounds.rs`; the portable tests check the filter against retail's measured
frequency response and the static's level.
