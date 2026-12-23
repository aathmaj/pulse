# Pulse

**A native, GPU-accelerated real-time visual programming and multimedia synthesis studio in Rust.**

Pulse is an open-source counterpart to TouchDesigner built from the ground up with `wgpu`, `egui`, `egui-snarl`, and `petgraph` — featuring a 6-family node graph (`TOP`, `CHOP`, `SOP`, `MAT`, `DAT`, `COMP`), 100K–1M GPU compute particles, Lucas-Kanade optical flow, 3D PBR instancing & SDF raymarching, live WGSL hot-reloading, lock-free audio/MIDI/OSC/webcam I/O, nested `BaseComp` macros, hot-loadable addons + GLSL→WGSL converter, and standalone player export.

---

## Live Animated Demos

| **100K GPU Particles + Lucas-Kanade Optical Flow** | **GPU-Instanced PBR 3D (`CopySop` + `PbrMat` + `Render3D`)** |
| :---: | :---: |
| ![Pulse 100K GPU Particles & Optical Flow](docs/demos/demo_particles_flow.gif) | ![Pulse PBR Instancing](docs/demos/demo_pbr_instanced.gif) |

| **3D SDF Smooth-Union Raymarcher + LFO** | **WGSL Compute + Kaleidoscope + Text + Trail Scope** |
| :---: | :---: |
| ![Pulse Raymarcher](docs/demos/demo_raymarch_sdf.gif) | ![Pulse Compute Kaleidoscope](docs/demos/demo_compute_kaleidoscope.gif) |

| **Chromatic Fluid Streaks + CRT Glitch** | **Dual-Hand Constellation Web (`HandTrack` + `Constellation`)** |
| :---: | :---: |
| ![Pulse Chromatic Streaks](docs/demos/demo_viral_streaks.gif) | ![Pulse Hand Constellation](docs/demos/demo_viral_hands.gif) |

### More High-Resolution Stills

| **Exact 3×3 Homography `QuadWarp` + `SlitScan`** | **Dense Feature ID Tracking (`FeatureTrack TOP`)** |
| :---: | :---: |
| ![Pulse QuadWarp Portal](docs/screenshots/pulse_viral_portal.png) | ![Pulse Dense Feature IDs](docs/screenshots/pulse_viral_features.png) |

| **Kinetic ASCII / Halftone + CRT** | **Audio-Reactive Feedback Fluid** |
| :---: | :---: |
| ![Pulse ASCII CRT](docs/screenshots/pulse_insta_ascii.png) | ![Pulse Fluid](docs/screenshots/pulse_fluid.png) |

---

## Highlights

- **Infinite Zoom/Pan Node Canvas (`egui-snarl` + `egui_wgpu::CallbackTrait`)**:
  - Color-coded typed pins and wires across 6 operator families: **TOP** (green), **CHOP** (blue), **SOP/SDF** (cyan), **MAT** (magenta), **DAT** (purple), and **COMP** (gold).
  - Live inline GPU texture previews inside TOP, Raymarch, Render 3D, and `BaseComp` nodes, plus real-time CHOP channel meters and Trail Scope waveforms.
- **High-Speed GPU Pipeline (`wgpu` + `petgraph`)**:
  - `petgraph::stable_graph::StableDiGraph` topological evaluator with double-buffered `Feedback` cycle-breaking.
  - Lifetime-tracked `TransientTexturePool` (`Rgba16Float`), `CacheTop` GPU ring buffers, and a pre-allocated uniform buffer pool (zero GPU buffer allocations per frame in steady state).
- **GPU Compute Particles & Optical Flow**:
  - `ParticleSim TOP`: Ping-pong `@compute` storage buffers simulating **10,000 to 1,000,000 particles** with curl turbulence, attractors, audio energy, and velocity-field advection.
  - `OpticalFlow TOP`: 3×3 Lucas-Kanade `@compute` pass outputting RG velocity vectors from `Webcam` or `MovieFileIn`.
- **3D PBR Mesh Instancing & SDF Raymarching**:
  - Procedural 3D triangle meshes (`Grid`, `Sphere`, `Box`, `Torus`, `Transform`, `Noise`, `Merge`, `CopySop` up to 64 GPU instances) paired with textured `PbrMat`, `GeometryComp`, and `RenderTop` (`Depth32Float` depth buffer), plus composable GPU SDF raymarching.
- **Exact 3×3 Projective Homography & Viral Effects**:
  - `QuadWarp TOP` computes an exact 3×3 planar homography matrix (`glam::Mat3`) on CPU for zero-artifact perspective warps, alongside `BlobTrack`, `FeatureTrack`, `SlitScan`, `ReactionFluid`, `Constellation`, `CrtGlitch`, and `AsciiHalftone`.
- **Nested Sub-Networks & Reusable Macros (`BaseComp`)**:
  - `InTop`/`OutTop`/`InChop`/`OutChop`/`InSop`/`OutSop` port nodes dynamically expose typed pins on `BaseComp`, with recursive evaluation, breadcrumb navigation, and `.pulse-comp.json` macro packaging in `macros/`.
- **Full Addon System & GLSL→WGSL Converter**:
  - Native Rust `PulseAddon` trait, hot-loaded `addons/*.json` manifests, and an in-app **Shadertoy / GLSL → Pulse WGSL** converter (`🧩 Addons`).
- **Lock-Free Real-Time I/O & Native Video**:
  - `AudioIn` (`cpal` + `rustfft` 512-point FFT + beat detection), `AudioOutChop` synth, `Midi` (`midir`), `Osc` (`rosc` UDP), `Webcam` (`nokhwa`), `MovieFileIn` (PNG/JPG/GIF/seq + optional `--features video` FFmpeg `.mp4`/`.mov`), and async `copy_texture_to_buffer` `MovieFileOut`.

---

## Completion Graph

```mermaid
flowchart LR
    subgraph Engine["Core GPU & Graph Engine (100%)"]
        E1["petgraph StableDiGraph<br/>Recursive BaseComp Eval ✅"]
        E2["TransientTexturePool<br/>Rgba16Float + Uniform Ring ✅"]
        E3["naga WGSL Validator<br/>Fragment + Compute Cache ✅"]
        E4["Feedback Double-Buffer<br/>& CacheTop Ring ✅"]
        E5["Git-Friendly .json<br/>Patches, Macros & Addons ✅"]
    end

    subgraph Operators["6 Operator Families (100%)"]
        O1["TOP (32 ops)<br/>ParticleSim 1M, OpticalFlow, QuadWarp 3x3,<br/>FeatureTrack, BlobTrack, SlitScan, ReactionFluid,<br/>Constellation, CrtGlitch, AsciiHalftone, Mirror,<br/>Noise, Ramp, Transform, Composite, Displace,<br/>Feedback, Cache, MovieIn/Out, Compute, Render3D ✅"]
        O2["CHOP (16 ops)<br/>AudioIn FFT+Beat, AudioOut, HandTrack, LFO,<br/>Math, Lag, Trigger ADSR, Speed, Trail, Timeline,<br/>Mouse, Merge, Noise, Constant, MIDI, OSC ✅"]
        O3["SOP / SDF (16 ops)<br/>Grid, Sphere, Box, Torus, Transform, Noise,<br/>Merge, CopySop Instancing, SdfPrimitive, SdfCombine,<br/>MeshGen, Camera, Light, RaymarchRender, In/Out ✅"]
        O4["MAT (2 ops)<br/>PbrMat (Textured), WireframeMat ✅"]
        O5["DAT (6 ops)<br/>Table, JsonParser, Text,<br/>RhaiScript, Execute, Evaluate ✅"]
        O6["COMP (3 ops)<br/>GeometryComp, WindowComp,<br/>BaseComp (Macros & Subnetworks) ✅"]
    end

    subgraph Studio["Studio UX & Runtime (100%)"]
        S1["Obsidian UI, OP Dock &<br/>Inline GPU Previews ✅"]
        S2["Drag-and-Drop CHOP<br/>Parameter Binding ✅"]
        S3["Timeline Transport, Tab Add,<br/>Ctrl+Z/Y/C/V, F1 Perform ✅"]
        S4["Standalone Player (--play),<br/>--screenshot & --capture-gif ✅"]
    end

    Engine --> Operators --> Studio
```

---

## Quick Start

### Prerequisites
- Rust toolchain (Edition 2024, tested with `rustc 1.100.0`)
- A GPU supporting `wgpu` (Vulkan, DirectX 12, or Metal)
- *(Optional)* FFmpeg development libraries when building with `--features video` for `.mp4`/`.mov` decode

### Build & Run Pulse
```bash
cargo run --release
```

### Launch Directly Into Any Preset
```bash
# 100K GPU Particles + Optical Flow: particles
# Viral & Insta presets: streaks, hands, portal, features, blob, curl, ascii, live
# Core presets: fluid, pbr, raymarch, compute, custom
cargo run --release -- --preset particles
```

### Standalone Player Mode
```bash
cargo run --release -- --play path/to/patch.json --fullscreen
```

### Automated Screenshot & Animated GIF Capture
```bash
cargo run --release -- --preset pbr --screenshot out.png
cargo run --release -- --preset pbr --capture-gif demo.gif
```

### Run Verification Tests
```bash
cargo test
```

---

## Studio Controls

| Shortcut / Action | Effect |
| :--- | :--- |
| **`Tab`** | Open searchable Quick-Add Operator Palette |
| **Right-Click Canvas / `OP Dock`** | Browse & spawn operators across all 6 families + `macros/` |
| **Drag CHOP Bar → Slider** | Bind any CHOP channel to modulate any parameter (`scale` + `offset`) |
| **`Ctrl+Z` / `Ctrl+Y`** | Undo / Redo graph edits |
| **`Ctrl+C` / `Ctrl+V`** | Copy / Paste selected node |
| **`F1`** | Toggle Perform Mode (fullscreen GPU output; `Esc` to exit) |
| **Scroll / Middle-Drag** | Zoom and pan the infinite node canvas |

---

## License & Roadmap

Licensed under the [MIT License](LICENSE). See [ROADMAP.md](ROADMAP.md) for the detailed plan through v2.0.
