# PoE2 Companion

Aplikasi desktop companion untuk Path of Exile 2 (Rust + Tauri 2 + Svelte).
Roadmap dan daftar fitur ada di [`plan.md`](plan.md).

## Kebutuhan

- Rust stable (toolchain `x86_64-pc-windows-msvc` dengan Visual Studio Build Tools, atau
  `x86_64-pc-windows-gnu` dengan MinGW yang punya `windres`)
- Node.js 20+
- WebView2 (sudah ada di Windows 11)

## Perintah

```bash
npm install                 # install dependency frontend + Tauri CLI
npm run tauri dev           # jalankan app (hot reload frontend)
npm run tauri build         # build installer NSIS ke target/release/bundle/

npm run check               # type check frontend
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace      # butuh ui/dist: jalankan `npm run build` dulu
```

## Struktur

```
Cargo.toml        workspace Rust
src-tauri/        app Tauri (command, window, config)
ui/               frontend Svelte + TypeScript + Vite
prototype/        eksperimen, contoh: tree-viewer.html
```

## Prototype skill tree

```bash
npm run tree-data           # buat prototype/tree-data.js dari data/1.0.0/data.json
start prototype/tree-viewer.html
```

Data tree diambil dari repo resmi GGG:
https://github.com/grindinggear/poe2-skilltree-export

## Catatan ToS

Semua fitur bersifat read-only: membaca `Client.txt`, clipboard, dan API resmi GGG.
Aplikasi tidak membaca memory game, tidak inject apa pun, dan tidak mengautomasi input.
