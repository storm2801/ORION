# ORION

<img src="assets/brand/orion.webp" width="120" alt="ORION logo">

Generative-art desktop tool for macOS: images and video → ASCII, halftone,
dot-matrix, Braille, line-art and procedural dot-grid warps. Real-time preview,
dark editorial UI (egui/eframe 0.29), fully offline, cross-platform-ready.

![ORION dot-grid warp in motion](assets/demo/orion-demo.gif "dot-grid warp animation")

**Repo:** `storm2801/ORION` · **Primary platform:** macOS · **Language:** Rust
edition 2021 · **License:** MIT

---

## Galería de estilos

Render del mismo planeta sintético, estilo por estilo (SVG estáticos, abrí en
cualquier navegador):

| Estilo | Preview | Archivo |
|--------|---------|---------|
| ASCII | <img src="assets/demo/ascii.svg" width="160"> | `assets/demo/ascii.svg` |
| Halftone | <img src="assets/demo/halftone.svg" width="160"> | `assets/demo/halftone.svg` |
| Dither | <img src="assets/demo/dither.svg" width="160"> | `assets/demo/dither.svg` |
| Dot-grid warp | <img src="assets/demo/dot-grid-warp.svg" width="160"> | `assets/demo/dot-grid-warp.svg` |
| Braille | <img src="assets/demo/braille.svg" width="160"> | `assets/demo/braille.svg` |
| Line-art | <img src="assets/demo/line-art.svg" width="160"> | `assets/demo/line-art.svg` |
| Dot-matrix | <img src="assets/demo/dot-matrix.svg" width="160"> | `assets/demo/dot-matrix.svg` |

<a href="assets/demo/dot-grid-warp-animated.svg"><img src="assets/demo/dot-grid-warp-animated.svg" width="260" alt="Animated dot-grid warp (SMIL)"></a>

Animación dot-grid warp cíclica (SMIL, `repeatCount='indefinite'`).

### Terminal ASCII (copia y pega)

```
assets/demo/ascii.txt
```

---

## Repo

```
ORION/
├── Cargo.toml                  # workspace + release profile
├── Cargo.lock
├── README.md                   # este archivo
├── assets/
│   ├── brand/                  # logo de marca (webp)
│   ├── demo/                   # renders del README (SVG/GIF/TXT)
│   ├── icons/                  # icono de app (PNG 1024×1024) para .app
│   └── presets/                # 5 presets JSON listos para cargar
└── crates/
    ├── orion-core/             # motor puro (sin UI): estilos, dithering,
    │   ├── config.rs           #   config serializable (serde), warp, 3D, pipeline
    │   ├── styles.rs           #   7 estilos, unit tests (sintéticos 64×64)
    │   ├── pipeline.rs         #   CancelToken, render()
    │   ├── warp.rs             #   hash2, warp_offset, ruido/olas/lente/swirl
    │   ├── image.rs, dither.rs, three.rs, error.rs
    ├── orion-app/              # eframe/egui estudio: tema dark editorial,
    │   ├── main.rs             #   entrada eframe
    │   ├── lib.rs              #   splash dot-matrix, presets, export real,
    │   │                       #   viewport zoom/pan, drag & drop, toasts
    │   └── theme.rs            #   colores de marca (#0A0A0C / #9AD4FF)
    └── orion-export/           # exportadores: SVG static/animado,
        ├── lib.rs              #   HTML/JS interactivo, GIF89a+LZW, ANSI,
        │                       #   ffmpeg MP4/WebM, rasterizador frame_to_rgb
        └── examples/gen_assets.rs
```

---

## Instalación

```bash
git clone https://github.com/storm2801/ORION.git
cd ORION
cargo build --release
./target/release/orion
```

**Requiere:** Rust estable (edition 2021). Para exportar MP4/WebM se necesita
`ffmpeg` en `PATH`.

### Comprobaciones de calidad (todas obligatorias antes de cada release)

```bash
cargo check --workspace
cargo test --workspace          # 41 tests (29 core + 12 export)
cargo clippy --workspace --all-targets -- -D warnings
```

---

## Arquitectura

- **`orion-core`** — motor de render puro, sin UI. Convierte luma en un
  `Frame` (glifos + puntos con coordenadas en unidades de celda). Estilos:
  ASCII, halftone, dither, dot-grid warp, Braille, line-art, dot-matrix texto.
  Warp procedural (ruido, olas, desplazamiento, lente, swirl) con semilla
  determinista; matemática 3D propia (`Vec3`, `Mat4`). Pipeline con `CancelToken`
  (`AtomicBool`) para cancelar renders en vuelo.
- **`orion-app`** — eframe/egui. Splash dot-matrix ORION con fade (~2 s), tema
  dark editorial negro profundo, top bar (Importar/Presets/Exportar, FPS y
  ms/frame), sidebar acordeón de 8 secciones, viewport con zoom/pan, split
  view, drag & drop, overlay de grid y tiempo. Exportación cableada a todos los
  formatos vía `rfd` save dialog. Presets JSON en `assets/presets/`: cargar,
  aplicar y guardar la config actual. Trabajo pesado en hilo de worker
  (`crossbeam-channel`) con cancel token; sliders con debounce de ~50 ms.
- **`orion-export`** — SVG estático y animado (SMIL), HTML/JS interactivo
  (reacción al cursor), ANSI truecolor, GIF89a con LZW (redimensionable,
  sub-bloques, bucle infinito), wrapper `ffmpeg` para MP4/WebM, rasterizador
  `frame_to_rgb` para exportes de vídeo.

Sin `unwrap()`/`expect()` en producción: `thiserror` en librerías,
`anyhow` en app y exportadores.

---

## Guía rápida

1. Arrastrá una imagen a la ventana, o elegí Procedural desde la barra superior.
2. Elegí un estilo en el sidebar (ASCII, halftone, dot-grid warp…).
3. Muevé sliders: warp, brillo, contraste, gamma, umbral, cols/rows.
4. Exportá: SVG estático/animado, HTML interactivo, GIF, ANSI, MP4/WebM.
5. Probá un preset de `assets/presets/`, o guardá tu config como preset nuevo.

---

## Desarrollar

### Asset demo

Regenerá los renders del README sin imágenes externas:

```bash
cargo run -p orion-export --example gen_assets
```

Escribe en `assets/demo/`: siete SVG estáticos, uno animado (SMIL), un GIF
dot-grid warp, una plantilla ASCII de terminal y un círculo procedural.

### Release para macOS

```bash
cargo build --release         # opt-level 3, LTO fat, 1 codegen-unit,
                              # panic=abort, binario despojado
./target/release/orion
```

Opcional: empaquetar en `.app` para macOS (por añadir).

---

## Roadmap

- [x] Motor `orion-core` con 7 estilos + warp + pipeline con cancel token
- [x] Studio UI `orion-app` con tema dark, viewport, worker + debounce
- [x] Exportadores `orion-export`: SVG, HTML/JS, GIF, ANSI, MP4/WebM
- [x] Botón "Exportar" cableado a los exportadores reales (save dialog `rfd`)
- [x] `assets/presets/` JSON + carga, aplicación y guardado de presets
- [x] Splash dot-matrix ORION con fade + logo de marca en el repo
- [x] Icono de app 1024×1024 (`assets/icons/orion-icon.png`)
- [ ] Fuentes de vídeo y webcam (hoy: imagen / procedural / 3D esfera)
- [ ] `.app` de macOS con `AppIcon.icns`

---

## Licencia

MIT — vea `LICENSE` (por añadir).

---

Hecho con Rust, egui y oscuridad editorial. ¡Gracias por usar ORION!
