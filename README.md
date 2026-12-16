<p align="center">
  <img src="assets/brand/banner.svg" width="860" alt="ORION — generative art studio">
</p>

<p align="center">
  <img src="assets/brand/orion.webp" width="92" alt="ORION logo">
</p>

<p align="center">
  <a href="https://github.com/storm2801/ORION/actions/workflows/ci.yml"><img src="https://github.com/storm2801/ORION/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/storm2801/ORION/releases/latest"><img src="https://img.shields.io/github/v/release/storm2801/ORION?color=9AD4FF" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-9AD4FF.svg" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/rust-2021-orange.svg?logo=rust" alt="Rust 2021">
  <img src="https://img.shields.io/badge/platform-macOS%20first-black.svg" alt="macOS first">
</p>

<p align="center">
  <strong>Estudio de arte generativo offline.</strong> Convertí imágenes en ASCII,
  halftone, dither, dot-matrix, Braille, line-art y dot-grid warps con vista
  previa en tiempo real, exportá a SVG/HTML/GIF/ANSI/MP4/WebM y guardá tus
  propios presets.
</p>

<p align="center">
  <img src="assets/demo/orion-demo.gif" width="640" alt="ORION dot-grid warp animado">
</p>

---

## Descargar y probar (macOS)

### Opción A — app lista para usar

1. Descargá **[ORION-macos-arm64.zip](https://github.com/storm2801/ORION/releases/latest)** desde *Releases*.
2. Descomprimí `ORION.app` y mové a Aplicaciones.
3. Abrilo con doble clic. La app está firmada ad-hoc (no notarizada): si macOS la bloquea,
   hace clic derecho → **Abrir**, o ejecutá:

   ```bash
   xattr -dr com.apple.quarantine /Applications/ORION.app
   open /Applications/ORION.app
   ```

Vas a ver un splash dot-matrix **ORION** (~2 s) y después el estudio.

### Opción B — desde código

Requeris Rust estable (2021). Para exportar MP4/WebM necesitás `ffmpeg` en `PATH`.

```bash
git clone https://github.com/storm2801/ORION.git
cd ORION
cargo build --release
./target/release/orion
```

### Cómo usar la herramienta

| Paso | Acción |
|------|--------|
| 1. Importar | Botón **Importar** (`Cmd+O`), o arrastrá una imagen (PNG/JPG/WebP/BMP/GIF) al viewport. También podés usar una fuente procedural. |
| 2. Elegir estilo | Sidebar → **Estilo**: ASCII, Halftone, Dither, Dot-grid warp, Braille, Line-art, Dot-matrix. |
| 3. Ajustar | Sliders con debounce de ~50 ms: warp (ruido/olas/lente/swirl), brillo, contraste, gamma, umbral, cols/rows, colores. |
| 4. Presets | Botón **Presets** (`Cmd+P`): 5 JSON en `assets/presets/`. Aplicá uno o guardá tu config actual con un nombre. |
| 5. Exportar | Botón **Exportar** (`Cmd+E`) o panel Exportar: SVG, SVG animado, HTML/JS interactivo, GIF, ANSI, MP4, WebM. |

- **Viewport**: rueda = zoom, arrastrar = mover, split view para comparar fuente/resultado.
- **Atajos**: `Cmd+O` importar · `Cmd+E` exportar · `Cmd+P` presets.

### Qué probar primero

1. Arrastrá una foto al viewport y cambiá entre estilos en el sidebar.
2. Mové los sliders de **Warp** y **Brillo** mientras mirás la vista previa.
3. Cargá el preset **Halftone Retro** o **Ascii Clásico**.
4. Exportá a **GIF** o **HTML** y abrí el archivo: el HTML reacciona al cursor.
5. Guardá tu propio preset con un nombre nuevo en `assets/presets/`.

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

**Terminal ASCII** (`assets/demo/ascii.txt`):

```
assets/demo/ascii.txt
```

---

## Tecnologías

| Capa | Tecnología | Uso |
|------|------------|-----|
| Lenguaje | Rust 2021 | Workspace de 3 crates, sin `unwrap()`/`expect()` en producción |
| UI | `egui` / `eframe` 0.29 | Tema dark editorial, paneles, drag & drop, splash, viewport |
| Diálogos | `rfd` 0.13 | Diálogo nativo de guardar/abrir archivo |
| Datos | `serde` + `serde_json` | Config serializable y presets JSON |
| Imágenes | `image` 0.25 | Decode/encode y rasterizado |
| Concurrencia | `crossbeam-channel` + `AtomicBool` | Worker de render en hilo aparte con cancel token |
| Errores | `thiserror` (libs) / `anyhow` (app, export) | Sin pánicos por errores recuperables |
| Vídeo | `ffmpeg` (CLI) | Encode MP4/WebM desde secuencia PNG |
| 3D | Matemática propia (`Vec3`, `Mat4`) | Proyección de esfera wireframe/dot como fuente |
| Calidad | `cargo test`, `clippy -D warnings`, `rustfmt`, GitHub Actions | 41 tests, CI macOS + Linux |

Dependencias mínimas, sin runtime web, sin red, sin cuentas: **100% offline**.

---

## Arquitectura

```text
ORION/
├── assets/
│   ├── brand/                  # banner.svg, orion.webp (logo)
│   ├── demo/                   # renders del README (SVG/GIF/TXT)
│   ├── icons/                  # ORION_BG.webp, orion-icon.png, AppIcon.icns
│   └── presets/                # 5 presets JSON listos para cargar
├── crates/
│   ├── orion-core/             # motor puro (sin UI)
│   │   ├── config.rs           #   Config + sub-tipos, serde, defaults
│   │   ├── styles.rs           #   7 estilos, unit tests 64×64
│   │   ├── pipeline.rs         #   CancelToken, render()
│   │   ├── warp.rs             #   hash2, warp_offset, ruido/olas/lente/swirl
│   │   ├── image.rs            #   carga/ajuste de imagen
│   │   ├── dither.rs           #   dithering (Bayer, etc.)
│   │   ├── three.rs            #   Vec3, Mat4, Model3d, render_scene()
│   │   └── error.rs
│   ├── orion-app/              # estudio eframe/egui
│   │   ├── main.rs             #   entrada, icono de ventana, tamaño mínimo
│   │   ├── lib.rs              #   splash, presets, export, worker, viewport, atajos
│   │   └── theme.rs            #   paleta (#0A0A0C / #9AD4FF)
│   └── orion-export/           # exportadores
│       ├── lib.rs              #   SVG static/animado, HTML/JS, GIF89a+LZW, ANSI,
│       │                       #   ffmpeg MP4/WebM, rasterizador frame_to_rgb
│       └── examples/gen_assets.rs
├── scripts/
│   ├── make-icon.sh            # webp → PNG redondeado 1024 + AppIcon.icns
│   ├── make-icon.swift         # máscara de esquinas macOS
│   ├── make-banner.py          # genera assets/brand/banner.svg
│   └── bundle-macos.sh         # ORION.app + zip distribuir
├── .github/workflows/ci.yml    # fmt + clippy + tests + release build
├── CHANGELOG.md
└── LICENSE (MIT)
```

- **`orion-core`** — render puro: luma → `Frame` (glifos + puntos en unidades de
  celda), 7 estilos, warp procedural determinista (semilla), matemática 3D
  propia, pipeline con `CancelToken` (`AtomicBool`) para cancelar renders en vuelo.
  `Config` se serializa a JSON omitiendo `source` y `filter` (defaults al cargar).
- **`orion-app`** — splash dot-matrix con fade (~2 s), top bar (Importar /
  Presets / Exportar, FPS y ms/frame), sidebar acordeón de 8 secciones,
  viewport con zoom/pan/split, drag & drop, toasts, barra inferior con estado y
  versión. Render en worker (`crossbeam-channel`) y sliders con debounce ~50 ms.
- **`orion-export`** — SVG estático y animado (SMIL), HTML/JS interactivo
  (reacción al cursor), ANSI truecolor, GIF89a con LZW (paleta 64 colores,
  bucle infinito, redimensionable), wrapper `ffmpeg` para MP4/WebM, y
  rasterizador `frame_to_rgb`.

---

## Calidad y tests

Puertas obligatorias antes de cada release:

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace          # 41 tests (29 core + 12 export)
cargo clippy --workspace --all-targets -- -D warnings
```

CI corré estas puertas en macOS y Linux en cada push/PR (`.github/workflows/ci.yml`).

---

## Desarrollar

### Regenerar assets demo

```bash
cargo run -p orion-export --example gen_assets
```

Escribe en `assets/demo/`: siete SVG estáticos, uno animado (SMIL), un GIF
dot-grid warp, una plantilla ASCII de terminal y un círculo procedural.

### Regenerar icono y banner

```bash
./scripts/make-icon.sh          # assets/icons/orion-icon.png + AppIcon.icns
python3 scripts/make-banner.py  # assets/brand/banner.svg
```

### Build de release y `.app`

```bash
cargo build --release           # opt-level 3, LTO fat, 1 codegen-unit,
                                # panic=abort, strip → binario ~8 MB arm64
./scripts/bundle-macos.sh       # dist/ORION.app + dist/ORION-macos-arm64.zip
```

---

## Roadmap

- [x] Motor `orion-core`: 7 estilos + warp + 3D + cancel token
- [x] Studio UI `orion-app`: tema dark, viewport, worker + debounce
- [x] Exportadores `orion-export`: SVG, HTML/JS, GIF, ANSI, MP4/WebM
- [x] Export real con diálogo nativo + presets JSON (cargar/aplicar/guardar)
- [x] Splash dot-matrix + logo de marca + icono de app + `.icns`
- [x] `.app` macOS descargable + CI + LICENSE
- [ ] Fuentes de vídeo y webcam
- [ ] Firma/notarización de `.app` para distribución sin avisos
- [ ] Builds para Windows/Linux

---

## Licencia

MIT — ver [`LICENSE`](LICENSE).

Hecho con Rust, egui y oscuridad editorial.
