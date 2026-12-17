# Pulse

**A native, GPU-accelerated real-time visual programming and multimedia synthesis studio in Rust.**

Pulse is an open-source counterpart to TouchDesigner built from the ground up with `wgpu`, `egui`, `egui-snarl`, and `petgraph` — featuring a 6-family node graph (`TOP`, `CHOP`, `SOP`, `MAT`, `DAT`, `COMP`), zero-allocation steady-state GPU uniform pooling, live WGSL fragment & compute hot-reloading, lock-free audio/MIDI/OSC/webcam I/O, Git-friendly `.json` patches, and a standalone player mode.

---

## Demo Screenshots

| **GPU-Instanced PBR 3D (`CopySop` + `PbrMat` + `Render3D`)** | **WGSL Compute + Kaleidoscope + Text + Trail Scope** |
| :---: | :---: |
| ![Pulse PBR Instancing](docs/screenshots/pulse_pbr.png) | ![Pulse Compute Kaleidoscope](docs/screenshots/pulse_compute.png) |

| **Audio-Reactive Feedback Fluid** | **3D SDF Smooth-Union Raymarcher** |
| :---: | :---: |
| ![Pulse Fluid](docs/screenshots/pulse_fluid.png) | ![Pulse Raymarcher](docs/screenshots/pulse_raymarch.png) |

---

## Highlights

- **Infinite Zoom/Pan Node Canvas (`egui-snarl` + `egui_wgpu::CallbackTrait`)**:
  - Color-coded typed pins and wires across 6 operator families: **TOP** (green), **CHOP** (blue), **SOP/SDF** (cyan), **MAT** (magenta), **DAT** (purple), and **COMP** (gold).
  - Live inline GPU texture previews inside TOP, Raymarch, and Render 3D nodes, plus real-time CHOP channel meters and Trail Scope waveforms.
- **High-Speed GPU Pipeline (`wgpu` + `petgraph`)**:
  - `petgraph::stable_graph::StableDiGraph` topological evaluator with double-buffered `Feedback` cycle-breaking.
  - Lifetime-tracked `TransientTexturePool` (`Rgba16Float`) with standardized bind-group layouts, `CacheTop` GPU ring buffers, and a pre-allocated uniform buffer pool (zero GPU buffer allocations per frame in steady state).
- **Live WGSL Fragment & Compute Hot-Reloading (`naga`)**:
  - Edit `CustomShader` (`@fragment`) and `ComputeShader` (`@compute @workgroup_size(8, 8, 1)`) nodes live with pre-compilation `naga` validation and inline error reporting that keeps the last valid pipeline running.
- **3D PBR Mesh & SDF Raymarching**:
  - Procedural 3D triangle meshes (`Grid`, `Sphere`, `Box`, `Torus`, `Transform`, `Noise`, `Merge`) paired with `PBR MAT` / `Phong MAT`, `Geometry COMP`, and `Render 3D TOP` (`Depth32Float` depth buffer), plus composable GPU SDF raymarching (`SdfPrimitive`, `SdfCombine`, `MeshGen`, `RaymarchRender`).
- **Lock-Free Real-Time I/O (`ringbuf`)**:
  - `Audio In` (`cpal` + `rustfft` 512-point FFT spectrum & beat detection), `MIDI In` (`midir`), `OSC In` (`rosc` UDP), and `Webcam In` (`nokhwa`) bridged to the render loop without blocking frames.
- **Drag-and-Drop Parameter Modulation & Beyond-TD Workflows**:
  - Drag any CHOP channel pill onto any Inspector slider with configurable `scale` and `offset`.
  - Git-friendly `.json` patch serialization (`ProjectFile`), 5 built-in starter presets, `Tab` quick-add operator palette, `F1` Perform Mode, borderless second-monitor `Out` viewport, UDP frame-beacon sharing, and standalone `--play` CLI playback.

---

## Completion Graph

```mermaid
flowchart LR
    subgraph Engine["Core GPU & Graph Engine (100%)"]
        E1["petgraph StableDiGraph<br/>Topological Evaluator ✅"]
        E2["TransientTexturePool<br/>Rgba16Float + Uniform Ring ✅"]
        E3["naga WGSL Validator<br/>Fragment + Compute Cache ✅"]
        E4["Feedback Double-Buffer<br/>& CacheTop Ring ✅"]
        E5["Git-Friendly .json<br/>Serialization + 5 Presets ✅"]
    end

    subgraph Operators["6 Operator Families (100%)"]
        O1["TOP (23 ops)<br/>Noise, Ramp, Transform, Composite,<br/>Displace, Level, HSV, ChromaKey,<br/>Lookup, Mirror, Blur, Edge, Feedback,<br/>Cache, Webcam, Text, Circle, Constant,<br/>MovieFileIn, Custom/Compute WGSL, Render3D, Out ✅"]
        O2["CHOP (14 ops)<br/>AudioIn FFT+Beat, LFO, Math, Lag,<br/>Trigger ADSR, Speed, Trail, Timeline,<br/>Mouse, Merge, Noise, Constant, MIDI, OSC ✅"]
        O3["SOP / SDF (13 ops)<br/>Grid, Sphere, Box, Torus, Transform,<br/>Noise, Merge, SdfPrimitive, SdfCombine,<br/>MeshGen, Camera, Light, RaymarchRender ✅"]
        O4["MAT (2 ops)<br/>PbrMat, WireframeMat ✅"]
        O5["DAT (6 ops)<br/>Table, JsonParser, Text,<br/>RhaiScript, Execute, Evaluate ✅"]
        O6["COMP (3 ops)<br/>GeometryComp, WindowComp, BaseComp ✅"]
    end

    subgraph Studio["Studio UX & Runtime (100%)"]
        S1["egui-snarl Canvas +<br/>Inline GPU Previews ✅"]
        S2["Drag-and-Drop CHOP<br/>Parameter Binding ✅"]
        S3["Timeline Transport +<br/>Tab Quick-Add + F1 Perform ✅"]
        S4["Standalone Player (--play)<br/>& --screenshot Capture ✅"]
    end

    Engine --> Operators --> Studio
```

| Subsystem | Scope | Status |
| :--- | :--- | :--- |
| **Core Graph & Memory** | `StableDiGraph`, `Feedback` cycle-breaking, `Rgba16Float` pool, zero-alloc uniform ring | Complete |
| **TOP Operators** | 23 texture operators (2D procedural, compositing, keying, LUT, compute, 3D render, webcam, image) | Complete |
| **CHOP Operators** | 14 control operators (FFT audio + beat, LFO, ADSR trigger, speed, trail scope, MIDI, OSC, mouse) | Complete |
| **SOP / SDF Operators** | 13 3D operators (indexed meshes, vertex noise, CSG SDF raymarching, camera, light) | Complete |
| **MAT Operators** | 2 material operators (`PbrMat`, `WireframeMat`) | Complete |
| **DAT Operators** | 6 data/script operators (`Table`, `JsonParser`, `Text`, `RhaiScript`, `ExecuteDat`, `EvaluateDat`) | Complete |
| **COMP Operators** | 3 component operators (`GeometryComp`, `WindowComp`, `BaseComp`) | Complete |
| **Studio UX & Player** | Live previews, CHOP drag-drop binding, Timeline bar, `Tab` palette, `F1` Perform, `--play`, `--screenshot` | Complete |

---

## Architecture

```mermaid
flowchart LR
    subgraph IO["Background I/O Threads (Lock-Free ringbuf)"]
        A["Audio (cpal + rustfft)"]
        M["MIDI (midir) & OSC (rosc)"]
        W["Webcam (nokhwa)"]
    end

    subgraph Eval["GraphEngine (petgraph StableDiGraph)"]
        CHOP["CHOP / DAT Eval"]
        SOP["SOP / MAT / COMP Eval"]
        TOP["TOP / Compute / Raymarch / 3D PBR"]
        POOL["TransientTexturePool (Rgba16Float)"]
    end

    subgraph UI["eframe + egui_wgpu"]
        CANVAS["egui-snarl Canvas + Inline Previews"]
        INSP["Inspector + CHOP Bindings"]
        OUT["Output Monitor / Perform / Out Window"]
    end

    IO --> CHOP
    CHOP -->|Modulation| SOP
    CHOP -->|Modulation| TOP
    SOP --> TOP
    POOL <--> TOP
    TOP -->|egui_wgpu::CallbackTrait| CANVAS
    TOP -->|egui_wgpu::CallbackTrait| OUT
    CHOP --> INSP
```

### Module Layout

```text
src/
├── main.rs                  # eframe/wgpu app shell, CLI (--play, --fullscreen, --preset, --screenshot)
├── lib.rs                   # Crate exports
├── engine/
│   ├── graph.rs             # StableDiGraph topological evaluator & Feedback cycle-breaking
│   ├── texture_pool.rs      # TransientTexturePool (Rgba16Float), CacheTop ring, uniform buffer pool
│   ├── shader.rs            # naga WGSL validator & RenderPipeline / ComputePipeline cache
│   ├── project.rs           # .json patch serialization & 5 built-in starter presets
│   └── sharing.rs           # UDP frame-beacon sharing bridge
├── nodes/
│   ├── mod.rs               # NodeKind, NodeData, PinFamily (6 families), ParamBinding
│   ├── top/                 # 23 TOP operators, WGSL shaders, nokhwa webcam capture
│   ├── chop/                # 14 CHOP operators, cpal+rustfft audio, midir+rosc listeners
│   ├── sop/                 # 13 SOP/SDF operators, procedural meshes, PBR 3D & raymarch renderers
│   ├── mat/                 # PBR & Phong material evaluators
│   └── dat/                 # Table, JSON, Text, and Rhai scripting evaluators
└── ui/
    ├── canvas.rs            # SnarlViewer implementation, operator catalog & inline scopes/previews
    ├── inspector.rs         # Parameter inspector, CHOP drag-drop binding, WGSL/Rhai editors
    └── preview.rs           # egui_wgpu::CallbackTrait Rgba16Float -> surface blit renderer
```

---

## Quick Start

### Prerequisites
- Rust toolchain (Edition 2024, tested with `rustc 1.100.0`)
- A GPU supporting `wgpu` (Vulkan, DirectX 12, or Metal)

### Build & Run Pulse
```bash
cargo run --release
```

### Launch with a Specific Preset
```bash
# Available presets: fluid, raymarch, custom, pbr, compute
cargo run --release -- --preset pbr
```

### Standalone Player Mode
Play a saved `.json` patch without the editor UI:
```bash
cargo run --release -- --play path/to/patch.json --fullscreen
```

### Capture a Screenshot Headlessly / Automated
```bash
cargo run --release -- --preset raymarch --screenshot out.png
```

### Run Verification Tests
Validates all built-in WGSL fragment, compute, raymarch, and PBR 3D shaders with `naga`, verifies `.json` preset roundtrips, and tests CHOP/SOP/MAT/Rhai evaluation:
```bash
cargo test
```

---

## Studio Controls

| Shortcut / Action | Effect |
| :--- | :--- |
| **`Tab`** | Open searchable Quick-Add Operator Palette |
| **Right-Click Canvas** | Open categorized 6-family operator menu |
| **Drag CHOP Bar → Slider** | Bind any CHOP channel to modulate any parameter (`scale` + `offset`) |
| **`F1`** | Toggle Perform Mode (fullscreen GPU output) |
| **`Esc`** | Close Quick-Add Palette / exit Perform Mode |
| **Scroll / Middle-Drag** | Zoom and pan the infinite node canvas |

---

## Custom WGSL Shader Interface

### Fragment (`Custom WGSL TOP`)
The standardized preamble provides `TopUniforms` (`u.time`, `u.delta_time`, `u.resolution`, `u.p0..u.p2`), `tex0`, `tex1`, `samp`, and `vs_main`:

```wgsl
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let base = textureSample(tex0, samp, uv);
    let wave = 0.5 + 0.5 * sin(uv.x * 12.0 + u.time * 2.0 + cos(uv.y * 8.0 - u.time));
    let accent = vec3<f32>(wave, 0.4 + 0.4 * sin(u.time), 1.0 - wave);
    let col = mix(accent, base.rgb, step(0.01, dot(base.rgb, vec3<f32>(1.0))));
    return vec4<f32>(col, 1.0);
}
```

### Compute (`Compute WGSL TOP`)
Dispatches `@workgroup_size(8, 8, 1)` writing directly to `out_tex` (`texture_storage_2d<rgba16float, write>`):

```wgsl
@compute @workgroup_size(8, 8, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dims = vec2<u32>(u.resolution);
    if (gid.x >= dims.x || gid.y >= dims.y) { return; }
    let uv = vec2<f32>(gid.xy) / max(u.resolution, vec2<f32>(1.0));
    let ring = 0.5 + 0.5 * sin(length((uv - 0.5) * 4.0) * 8.0 - u.time * 3.0);
    textureStore(out_tex, vec2<i32>(gid.xy), vec4<f32>(ring * 0.3, ring * 0.85, 0.8, 1.0));
}
```

---

## License

Licensed under the [MIT License](LICENSE). See [ROADMAP.md](ROADMAP.md) for the detailed plan through v2.0.
