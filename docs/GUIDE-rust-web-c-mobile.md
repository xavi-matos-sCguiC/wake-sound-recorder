# Guide: taking the Rust audio code to the web (WebAssembly), C, and mobile

> **Project check:** you're in **wake-sound-recorder** (`xavi-matos-sCguiC/wake-sound-recorder`).
> Today the analysis exists twice: in JavaScript (`index.html`) and in Rust (`cli/src/main.rs`). This guide shows how one Rust core could serve the web, C and mobile apps instead.

"Transcription" means two things in this project, and this guide covers both:

1. **Code translation**: moving Rust code to WebAssembly, connecting it to C, and calling it from Swift and Kotlin.
2. **Speech transcription**: running Whisper speech-to-text from Rust, C, the browser or a phone.

---

## 1. The target shape: one Rust core, many front ends

```
wake-sound-recorder/
├─ core/        # library crate: analyze, highpass, render_alarm, spectrogram (no file or OS access)
├─ cli/         # binary: reads and writes WAV/PNG, calls core
├─ web/         # wasm-bindgen wrapper: index.html calls core in the browser
├─ ffi/         # C ABI wrapper: a header file for C/C++ (and anything that speaks C)
└─ mobile/      # UniFFI wrapper: Swift (iOS) and Kotlin (Android)
```

The rule that makes this work: **`core` only takes and returns numbers and slices** (`&[f32]`, sample rate, settings) and never touches files, the mic or the network. Each wrapper does the platform-specific input and output.

First step, whenever we pick this up: move `analyze`, `checklist`, `highpass`, `render_alarm` and the spectrogram math out of `cli/src/main.rs` into `core/src/lib.rs`, and move the unit tests with them. The tests in `tests/cases.json` keep checking the CLI, so we'll know nothing changed.

---

## 2. Rust → the web (WebAssembly)

**Toolchain (rule 23, rustup only):**

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack          # builds and generates the JS glue
```

**Wrapper (`web/src/lib.rs`):**

```rust
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn analyze_json(samples: &[f32], sample_rate: u32) -> Result<String, JsError> {
    let a = wake_core::analyze(samples, sample_rate).map_err(|e| JsError::new(&e))?;
    Ok(wake_core::to_json(&a))
}
```

**Build and use:**

```sh
wasm-pack build web --target web --release   # -> web/pkg/*.js + *.wasm
```

```js
import init, { analyze_json } from './pkg/wake_web.js';
await init();
const report = JSON.parse(analyze_json(monoFloat32Array, 48000));
```

What stays in JavaScript: **recording from the mic** (`getUserMedia` and `MediaRecorder`), decoding (`decodeAudioData`), drawing and downloads. Rust/WASM takes over the number crunching: FFTs, filters, analysis. The wasm file goes next to `index.html`, so it works on GitHub Pages and HostArmada alike.

**Hosting notes:**

- Serve `.wasm` with MIME type `application/wasm`. GitHub Pages does this already. On Apache: `AddType application/wasm .wasm`.
- **Multi-threaded WASM** needs `SharedArrayBuffer`, which needs two response headers: `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`. **GitHub Pages can't set these; your HostArmada Apache can** (`Header set ...` in `.htaccess` or the vhost config). Single-threaded WASM works everywhere.

> **Project check:** **wake-sound-recorder**, web section done. Next: C.

---

## 3. Rust ↔ C

### Rust exposed to C (and C++, Python ctypes, Swift, anything with a C FFI)

```toml
# ffi/Cargo.toml
[lib]
crate-type = ["cdylib", "staticlib"]   # .so/.dylib/.dll and .a/.lib
```

```rust
// ffi/src/lib.rs
#[repr(C)]
pub struct WakeAnalysis { pub length_s: f64, pub pitch_hz: f64, pub rms_db: f64, pub bass_share: f64 }

/// # Safety: `samples` must point to `len` valid floats.
#[no_mangle]
pub unsafe extern "C" fn wake_analyze(samples: *const f32, len: usize, sr: u32, out: *mut WakeAnalysis) -> i32 {
    if samples.is_null() || out.is_null() { return -1; }
    let x = std::slice::from_raw_parts(samples, len);
    match wake_core::analyze(x, sr) {
        Ok(a) => { *out = WakeAnalysis { length_s: a.dur, pitch_hz: a.pitch, rms_db: a.rms_db(), bass_share: a.bands[0] }; 0 }
        Err(_) => -2,
    }
}
```

Generate the header automatically with **cbindgen** (`cargo install cbindgen`, then `cbindgen --lang c -o wake.h ffi`). Never write the header by hand.

### C used from Rust

- **bindgen** reads a C header and writes the matching Rust `extern` declarations.
- The **cc** crate compiles C files as part of `cargo build`, so no separate makefile is needed.
- A `-sys` crate (for example `whisper-rs-sys`) bundles both. A safe wrapper crate (`whisper-rs`) goes on top.

### Translating source code between C and Rust

- **C → Rust source:** `c2rust` converts C into (unsafe) Rust that compiles, which you then clean up into idiomatic Rust by hand. Worth it for small, self-contained C DSP code. For big libraries, binding them with bindgen is usually better.
- **Rust → C source:** no mainstream tool does this. Expose a C ABI as above instead.

> **Project check:** **wake-sound-recorder**. Next: phones.

---

## 4. Rust → mobile (Swift, Kotlin, and friends)

**UniFFI** (from Mozilla, and used in Firefox) generates Swift and Kotlin bindings from one Rust definition. That's the recommended route here.

```rust
// mobile/src/lib.rs
uniffi::setup_scaffolding!();

#[derive(uniffi::Record)]
pub struct Report { pub length_s: f64, pub pitch_hz: f64, pub note: String, pub warnings: Vec<String> }

#[uniffi::export]
pub fn analyze(samples: Vec<f32>, sample_rate: u32) -> Report { /* call wake_core */ }
```

| Platform | Rust targets (via `rustup target add`) | Packaging | Calls Rust from |
|---|---|---|---|
| Android | `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` | `cargo-ndk` → `.so` in `jniLibs/` | Kotlin (UniFFI) or Java (JNI) |
| iOS | `aarch64-apple-ios`, `aarch64-apple-ios-sim` | XCFramework or `cargo swift package` | Swift (UniFFI) |
| Kotlin Multiplatform | both of the above | Gobley (UniFFI for KMP) | Shared Kotlin |
| React Native | both of the above | `uniffi-bindgen-react-native` | TypeScript |
| Flutter | both of the above | `flutter_rust_bridge` | Dart |

Notes:

- **iOS builds need a Mac with Xcode.** Your Ubuntu server can build and test Android, the web and the CLI, but not iOS.
- Recording on the phone stays native (AVAudioEngine on iOS, AudioRecord on Android). Pass the float samples to Rust for analysis.
- The web app already runs on phones with no install. Native apps are worth it for background recording, true alarm integration, or offline use without a browser.

---

## 5. Speech transcription across all of these

| Where | Engine | Notes |
|---|---|---|
| Browser (today) | Transformers.js + Whisper (ONNX) | What `index.html` uses: no build step, runs on the device, about 40 MB for tiny |
| Browser (alternative) | whisper.cpp compiled to WASM (Emscripten) | Faster with threads, but needs `SharedArrayBuffer`, so host it on HostArmada with the COOP/COEP headers above |
| Rust CLI or server | `whisper-rs` (Rust bindings to whisper.cpp, a C/C++ library) | Uses ggml model files. Builds on Linux, macOS and Windows. This is how `wake-sound transcribe` would work |
| C / C++ | whisper.cpp directly | Plain C-style API |
| iOS / Android | whisper.cpp (Core ML / NEON acceleration) or Rust via UniFFI + whisper-rs | Same model files everywhere |

Every engine wants **16 kHz mono float samples**. Our core's resampler (already written in JS in `index.html`) should move into `core` so every platform prepares audio the same way.

**Model files and rule 23's environment check:** model files are large, so don't commit them. Keep them in a `models/` folder (git-ignored) and fetch them with `make models`. A missing model should stop the build with a line like:

```
ENV_ERROR code=no_model found=missing expected=models/ggml-tiny.bin fix=make_models
```

---

## 6. Suggested order (one item per sprint)

1. Split `core/` out of `cli/` and keep every test green.
2. `web/` via wasm-pack, and switch `index.html` analysis to WASM (keep the JS fallback).
3. `wake-sound transcribe` in the CLI via whisper-rs, plus `make models`.
4. `ffi/` + cbindgen header, with a tiny C test program in CI.
5. `mobile/` via UniFFI: Android first (buildable on Ubuntu), iOS when a Mac is available.

> **Project check:** end of guide, still **wake-sound-recorder**.

## Sources

- UniFFI (Mozilla), Kotlin/Swift/Python bindings and the third-party list (React Native, KMP/Gobley, C#, Go, Dart): https://github.com/mozilla/uniffi-rs · https://docs.rs/crate/uniffi/latest
- Mozilla Hacks, *Autogenerating Rust-JS bindings with UniFFI*: https://hacks.mozilla.org/2023/08/autogenerating-rust-js-bindings-with-uniffi/
- wasm-bindgen: https://rustwasm.github.io/wasm-bindgen
- whisper.cpp WebAssembly example (Emscripten build, SIMD, mic or file input): https://cdn.jsdelivr.net/npm/nodejs-whisper@0.3.0/cpp/whisper.cpp/examples/whisper.wasm/README.md
- whisper-rs, Rust bindings to whisper.cpp: https://docs.rs/crate/whisper-rs/latest
- Transformers.js (what the web page uses): https://www.npmjs.com/package/@huggingface/transformers
