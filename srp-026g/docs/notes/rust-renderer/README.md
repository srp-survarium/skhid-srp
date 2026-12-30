# The Rust renderer: plan

Part 6 of [PLAN-RUST-ENGINE.md](../../PLAN-RUST-ENGINE.md). The rules are in [renderer/AGENTS.md](../../../renderer/AGENTS.md). First round,
2026-12-23: five notes from reading and counting. 2026-12-24: files, scene, shaders of solid materials and a viewer that draws still maps with them, their decals, sky and fog, and ends as the game's picture does, with the light of probes and ambient lights but without sun and lamps (A1, A2, A3 and half of A4); each note says what of it is built. No time of the new renderer has been measured.

| Note | Answers |
|---|---|
| [cut.md](cut.md) | Where the new renderer takes over from the old one in the running game |
| [frame.md](frame.md) | How a frame is made: passes, light, shadows, what is drawn, anti-aliasing |
| [shaders.md](shaders.md) | From 14,745 compiled programs to 23 WGSL sources and one material record |
| [scene.md](scene.md) | What a map is made of, how it lies in memory, who reads the files |
| [proof.md](proof.md) | How the picture is held to the original, and how a difference gets its row |

## The design in ten lines

1. The cut is the old renderer's outer edge: 57 commands, 31 resource classes, a few direct calls and shared values. The old constructor
   never runs, so there is no Direct3D device, no 320 MiB arena, and no file loaded twice.
2. One adapter crate knows addresses. It turns commands into one `Command` enum. All other crates are safe and serve the 64-bit
   program unchanged.
3. One crate, `game-files`, defines each file format once. The renderer, the bake, the bots and the server use it.
4. A map is still data in dense columns, and its draw list is sorted at loading. A frame only marks what is visible.
5. Solid things are deferred, see-through things forward, with the same light functions.
6. A thin first pass knows each pixel's surface, depth and motion. Everything that needs these reads them there.
7. What is visible is decided from this frame's own depth. Shadows of still things are drawn once and lie fixed in the world.
8. Baked shade, and baked light when it exists, enter in one place, in the ambient light.
9. 27 to 57 pipelines for a map's own surfaces. A switch is data unless the shape of the program changes.
10. Each step is held to a stage of the original before the next begins.

## Where the notes disagreed

| Question | Taken | Why |
|---|---|---|
| Who makes the list of visible things (scene 3.4, frame 7) | The processor tests the view's frustum, the graphics card the depth | Only this frame's depth says what is hidden (rule 3) |
| Vertex colour as a stream of its own, or in every still mesh (scene 3, shaders 2.4) | In every still mesh | 9 to 13 pipelines fewer a map for 3 to 11 MiB. The draw must still say which meshes have none of their own (scene 3.2) |
| Order: light first, or the end of the picture first (scene 7, frame 10) | frame 10 | Every later step is then seen as a player sees it |
| Drop FXAA (frame 8) | It stays, beside SMAA and TAA | The owner: its softer picture is a reason of its own to choose it |
| wgpu 27 or newer | 31.0.1 | The notes were checked against its source or change log |

## Order of work

Three lines side by side. The viewer does not wait for the game, and the game does not wait for the viewer's light.

**A. Files and viewer** (64-bit, no game)

| Step | What | Done when |
|---|---|---|
| A1 | `game-files`: configs, project, models, meshes, materials, textures (scene 4.3, steps 1 to 3) | The same scene as the bake's reader on every map |
| A2 | `#[shared]` records and the interpreter of shipped programs (shaders 3.7, 6.2) | The interpreter agrees with Direct3D on the programs of A3 |
| A3 | Viewer, frame 10 steps 1 to 3: shapes, then surfaces, then decals | Depth, normals and materials within proof.md's limits on four maps |
| A4 | Steps 4 to 7: the end of the picture, rooms, sun, lamps | All light of a still map within the limits. Useful for map work from here on |
| A5 | Steps 8 to 10: baked shade, glass and water, exposure and bloom | A still map's final picture, with every difference in the table |
| A6 | Steps 11 to 14: culling, people and grass, anti-aliasing, particles | The whole frame |

**B. The game** (32-bit, the running client)

| Step | What | Done when |
|---|---|---|
| B0 | Measure wgpu in a 32-bit program: address space with London uploaded, on Direct3D 12 and Vulkan | The number is known. **If it does not fit, the renderer waits for the 64-bit program, and lines A and C lose nothing** |
| B1 | The adapter beside the old renderer: every command read into `Command` and recorded | Recorded matches without one unknown command |
| B2 | Our resource classes, the old renderer off, one plain colour as the picture | A match is played to its end like that |
| B3 | The frame of line A, stage by stage | The game looks as the viewer does |

**C. Proof** (serves today's renderer from the first day)

| Step | What | Done when |
|---|---|---|
| C1 | `stages` line in patch 176, then the reference recorded twice (proof 2.2) | The noise of every stage is known |
| C2 | `stage-diff` and its page (proof 3) | It finds each planted fault of proof 9 |
| C3 | The same point from many views; paths (proof 4) | The released game fails it, a baked picture passes |

Players get the new renderer after B3 and after the native interface is complete: Scaleform draws with Direct3D 11, which wgpu does not
have. Until then the interface's bridge serves for tests.

## What could still turn the design

- Address space in the 32-bit process (B0).
- The cost of the thin pass, and of light on glass and smoke (frame 3.4 has the limits and what follows if they are passed).
- Anti-aliasing with render scale: its rules have never run. It is step 13 so that nothing waits for it.
- 11 textures read where the old program read about 4 (shaders 9.1).
