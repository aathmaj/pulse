# Prism Studio

A native, GPU-accelerated real-time visual programming and multimedia synthesis studio in Rust — inspired by TouchDesigner and powered by `wgpu`, `egui`, and `egui-snarl`.

## Features

- **Infinite Zoom/Pan Node Graph (`egui-snarl` + `egui_wgpu::CallbackTrait`)**:
  - Color-coded typed pins and wires across 4 operator families: **TOP** (green), **CHOP** (blue), **SOP/SDF** (cyan), and **DAT** (purple).
  - Live inline GPU texture previews inside TOP & Raymarch nodes, draggable CHOP channel meters, and an Output Monitor panel.
- **High-Throughput GPU Pipeline (`wgpu` + `petgraph`)**:
  - `petgraph::stable_graph::StableDiGraph` topological evaluator with double-buffered `Feedback` cycle-breaking.
  - Lifetime-tracked `TransientTexturePool` (`Rgba16Float`) with standardized `BindGroupLayout` and automatic fallback textures for disconnected pins.
- **Live WGSL Hot-Reloading (`naga`)**:
  - Edit `Custom WGSL Shader` nodes in real time with pre-compilation `naga` syntax/type validation and inline error reporting (keeps the last valid pipeline running on errors).
- **Lock-Free Real-Time I/O (`ringbuf`)**:
  - `Audio In` (`cpal` + `rustfft` 512-point FFT spectrum & beat detection), `MIDI In` (`midir`), `OSC In` (`rosc` UDP), and `Webcam In` (`nokhwa`) bridged to the render loop via lock-free ring buffers.
- **Drag-and-Drop Parameter Binding**:
  - Drag any CHOP channel pill directly onto any parameter slider in the inspector with configurable `scale` and `offset`.
- **Beyond-TD Workflows**:
  - Git-friendly `.json` patch serialization (`ProjectFile`), built-in starter presets, borderless second-monitor `Out` viewport, Spout/Syphon/NDI-style UDP frame-beacon sharing, and a standalone player CLI mode (`--play`).

## Architecture

```
src/
├── main.rs                  # eframe/wgpu app shell, CLI (--play, --fullscreen), menus & telemetry
├── lib.rs                   # Crate exports
├── engine/
│   ├── graph.rs             # StableDiGraph topological evaluator & Feedback cycle-breaking
│   ├── texture_pool.rs      # TransientTexturePool (Rgba16Float) & standardized BindGroupLayout
│   ├── shader.rs            # naga WGSL validator & RenderPipeline cache
│   ├── project.rs           # .json patch serialization & built-in starter presets
│   └── sharing.rs           # UDP frame-beacon sharing bridge
├── nodes/
│   ├── mod.rs               # NodeKind, NodeData, PinFamily, ParamBinding
│   ├── top/                 # Noise, Ramp, Transform, Composite, Displace, Level, Blur, Edge, Feedback, Webcam, CustomShader, Out
│   ├── chop/                # AudioIn (cpal + rustfft), LFO, Math, Lag, ChopNoise, Midi (midir), Osc (rosc)
│   ├── sop/                 # SdfPrimitive, SdfCombine, MeshGen, Camera, Light, RaymarchRender
│   └── dat/                 # Table, JsonParser, Text, RhaiScript (rhai)
└── ui/
    ├── canvas.rs            # SnarlViewer implementation & right-click operator menu
    ├── inspector.rs         # Parameter inspector, CHOP drag-drop binding, WGSL/Rhai editors
    └── preview.rs           # egui_wgpu::CallbackTrait Rgba16Float -> surface blit renderer
```

## Operator Families

| Family | Wire Color | Operators |
| :--- | :--- | :--- |
| **TOP** (Texture) | Green | `Noise`, `Ramp`, `Transform`, `Composite`, `Displace`, `Level`, `Blur`, `Edge`, `Feedback`, `Webcam`, `CustomShader`, `Out` |
| **CHOP** (Channel) | Blue | `AudioIn`, `Lfo`, `Math`, `Lag`, `ChopNoise`, `Midi`, `Osc` |
| **SOP / SDF** (3D) | Cyan | `SdfPrimitive`, `SdfCombine`, `MeshGen`, `Camera`, `Light`, `RaymarchRender` |
| **DAT** (Data & Script) | Purple | `Table`, `JsonParser`, `Text`, `RhaiScript` |

## Quick Start

### Prerequisites
- Rust toolchain (Edition 2024, tested with `rustc 1.100.0`)
- A GPU supporting `wgpu` (Vulkan, DX12, or Metal)

### Build & Run Studio
```bash
cargo run --release
```

### Standalone Player Mode
Play a saved `.json` patch without the editor UI:
```bash
cargo run --release -- --play path/to/patch.json --fullscreen
```

### Run Tests
Validates all built-in WGSL shaders with `naga`, verifies `.json` preset serialization roundtrips, and tests CHOP/Rhai evaluation:
```bash
cargo test
```

## Custom WGSL Shader Interface

`Custom WGSL Shader` TOPs automatically include the standardized preamble (`TopUniforms`, `tex0`, `tex1`, `samp`, `vs_main`). Write your `@fragment` entry point:

```wgsl
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let base = textureSample(tex0, samp, uv);
    let wave = 0.5 + 0.5 * sin(uv.x * 12.0 + u.time * 2.0);
    return vec4<f32>(mix(vec3<f32>(wave, 0.3, 1.0 - wave), base.rgb, 0.5), 1.0);
}
```

## License

Licensed under the [MIT License](LICENSE).
