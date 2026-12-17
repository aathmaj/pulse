# Pulse Roadmap (v0.1 → v2.0)

This roadmap details the engineering milestones taking **Pulse** from its current v0.1 foundation to a full v2.0 distributed, cross-platform, GPU-first visual synthesis and live-performance platform.

---

## Milestone Overview

```mermaid
flowchart LR
    V01["v0.1 ✅<br/>6-Family Core<br/>WGSL + Raymarch + PBR<br/>Addons + 13 Presets"] --> V05["v0.5<br/>BaseComp I/O Macros<br/>1M GPU Particles<br/>FFmpeg Video"]
    V05 --> V10["v1.0<br/>ONNX Hand/Pose ML<br/>Spout/Syphon/NDI<br/>Art-Net DMX + Link"]
    V10 --> V15["v1.5<br/>Projection Mapping<br/>Full Audio DSP + CLAP<br/>Async Compute Queues"]
    V15 --> V20["v2.0<br/>WebGPU WASM Export<br/>CRDT Multi-User Jam<br/>Cluster LED Wall Sync"]
```

---

## v0.1 — Core Studio & 6-Family Baseline (Completed ✅)

- **Engine**: `petgraph::StableDiGraph` topological evaluator, `Feedback` double-buffered cycle-breaking, `TransientTexturePool` (`Rgba16Float`), zero-allocation uniform buffer pool, `naga` WGSL validator (`@fragment` & `@compute`).
- **Operators**: 60+ operators across `TOP`, `CHOP`, `SOP/SDF`, `MAT`, `DAT`, and `COMP` (including `RenderTop` PBR 3D with `CopySop` GPU instancing, `RaymarchRender`, `BlobTrack`, `FeatureTrack`, `QuadWarp`, `SlitScan`, `ReactionFluid`, `Constellation`, `CrtGlitch`, `AsciiHalftone`, `CurlParticles`).
- **I/O & Scripting**: Lock-free `ringbuf` bridges for `cpal`+`rustfft` audio, `midir` MIDI, `rosc` OSC, `nokhwa` webcam, `AudioOutChop`, and `rhai` scripting.
- **Addons & Runtime**: `PulseAddon` Rust trait, hot-loaded `addons/*.json`, GLSL/Shadertoy → WGSL converter, `.json` patch serialization, `Tab` quick-add, `OP Dock`, `Ctrl+Z/Y/C/V`, `F1` Perform Mode, `--play` standalone player, `--screenshot` capture, and Windows/macOS/Linux CI.

---

## v0.5 — Sub-Network Macros, GPU Particles & Native Video

### 1. Full `BaseComp` Sub-Network Evaluation & Macros
- **Exposed Port Nodes**: Add `InTop`, `OutTop`, `InChop`, `OutChop`, `InSop`, `OutSop` operators inside `BaseComp::subnetwork` (`src/nodes/mod.rs`).
- **Recursive Graph Evaluation**: Upgrade `GraphEngine::evaluate` (`src/engine/graph.rs`) to pass parent inputs into `BaseComp` sub-graphs and surface outputs back to parent wires.
- **Macro Packaging**: Save/load any `BaseComp` as a reusable `.pulse-comp.json` operator in `OP Create`.

### 2. Ping-Pong GPU Compute Particle System & Optical Flow
- **`ParticleSim TOP / SOP`**: Storage-buffer (`@group(0) @binding(...) var<storage, read_write>`) ping-pong `@compute` pass simulating 100k–1M particles with curl turbulence, attractors, and audio-reactive forces.
- **`OpticalFlow TOP`**: Lucas-Kanade / Horn-Schunck GPU compute pass outputting RG velocity vectors from `Webcam` or `MovieFileIn` to drive fluid displacement & particle advection.

### 3. Native Video Decode & Hardware-Encoded Export
- **Optional `video` Feature (`ffmpeg-next`)**: Decode `.mp4`, `.mov`, `.webm`, and `.mkv` in `MovieFileIn` with frame-accurate seeking and ring-buffered decode threads.
- **Hardware Export (`MovieFileOut`)**: Stream `Rgba16Float` frames via async `copy_texture_to_buffer` readback to H.264/HEVC/ProRes encoders without dropping editor FPS.

### 4. Exact Projective Homography in `QuadWarp TOP`
- Replace the iterative bilinear inverse in `SHADER_QUAD_WARP` (`src/nodes/top/shaders.rs`) with an exact 3×3 planar homography matrix computed per-frame on CPU (`glam::Mat3`) so arbitrary concave/extreme perspective warps have zero off-quad artifacts.

---

## v1.0 — Production Studio, On-Device ML Vision & Show Control

### 1. Local ONNX Runtime Vision (`ort` Feature)
- **`HandTrack CHOP` (Real ML)**: Run MediaPipe Palm + 21-Keypoint Hand Landmarker locally via `ort` (DirectML / CoreML / CUDA / CPU) on `Webcam` / `MovieFileIn` textures, outputting all 21 `(x, y, z)` landmarks per hand.
- **`PoseTrack CHOP` & `FaceMesh CHOP`**: Full-body 33-point skeleton and 468-point face landmarks for interactive installations.
- **`VectorDraw TOP`**: Instanced GPU line/circle renderer driven directly by CHOP landmark arrays (replacing fixed shader loops).

### 2. Zero-Copy Native Texture Sharing
- **Windows**: Native **Spout2** DX12/DX11 shared-handle interop (`sharing.rs`).
- **macOS**: Native **Syphon** Metal `IOSurface` zero-copy sharing.
- **Cross-Platform Network**: Optional **NDI SDK** sender/receiver TOPs for multi-machine LAN video routing.

### 3. Show-Control & Stage Lighting I/O
- **`ArtNetOut CHOP` & `SacnOut CHOP`**: Sample TOP pixel rows or CHOP channels and broadcast DMX512 universes over UDP to LED strips and stage fixtures.
- **`OscOut CHOP` & `MidiOut CHOP`**: Bi-directional hardware feedback for motorized faders, Launchpads, and external synths.
- **Ableton Link & MIDI Clock**: Sample-accurate beat/phase/tempo sync across networked performance rigs.

### 4. Canvas & Workflow Ergonomics
- Marquee box selection, multi-node drag/align/distribute, and colored comment/backdrop boxes.
- **Inline Parameter Expressions**: Toggle any Inspector slider between static value, CHOP binding, and live `rhai` expression (e.g. `sin(time * 2.0) * bass`).
- **VRAM & GPU Timestamp Profiler**: Per-node GPU pass timing (`wgpu::Features::TIMESTAMP_QUERY`) displayed right on each node badge.

---

## v1.5 — Projection Mapping, Full Audio DSP & Async Compute

### 1. Projection Mapping Suite (`Mapper COMP`)
- Multi-surface Bezier/mesh warping, soft-edge projector blending, black-level uplift compensation, and test-pattern generators for domes, architectural facades, and stage sets.

### 2. Modular Audio DSP & Plugin Hosting
- Expand `AudioOutChop` into a full polyphonic modular audio graph (`Oscillator`, `BiquadFilter`, `Envelope`, `Delay`, `ConvolutionReverb`, `Compressor` CHOPs) running on a dedicated lock-free `cpal` audio thread.
- Optional **CLAP / VST3** plugin host CHOP for loading external audio instruments and effects.

### 3. Async Compute & Multi-Pass Render Graph
- Automatic barrier/lifetime aliasing in `TransientTexturePool` and parallel `wgpu` command-encoder recording across independent graph branches.
- Half-resolution / mipmapped bloom & separable Gaussian blur passes for 4K 120 FPS performance.

---

## v2.0 — WebGPU Export, Collaborative Jamming & Cluster Rendering

### 1. One-Click WebGPU / WASM Player Export
- Bundle any `.json` Pulse patch + WGSL shaders into a standalone `wasm32-unknown-unknown` + WebGPU web app (`pulse export --web <patch.json>`) so creations run natively in browsers at 60–120 FPS.

### 2. CRDT Multi-User Live Jamming
- Real-time collaborative node-graph editing and parameter tweaking over QUIC/WebSocket using conflict-free replicated data types (CRDTs), with per-user cursor presence on the `egui-snarl` canvas.

### 3. Dynamic Native Addon ABI (`libloading`) & Addon Store
- Stable C-ABI / Rust plugin interface (`pulse_addon_v2`) allowing compiled `.dll` / `.dylib` / `.so` native addons to be hot-loaded from `addons/` at runtime alongside `.json` WGSL/Rhai packs.
- In-app **Addon Browser** to install, update, and share community operators and presets.

### 4. Headless Cluster Render Nodes (`Pulse Render Node`)
- `pulse --cluster-node` headless daemon with frame-locked timeline synchronization (PTP / NTP + genlock) for driving multi-display LED walls and multi-GPU installations.
