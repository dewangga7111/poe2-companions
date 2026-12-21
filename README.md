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
npm test                    # unit test frontend (vitest)
npm run dev                 # frontend saja di browser; buka /?demo&page=tree untuk data demo
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace      # butuh ui/dist: jalankan `npm run build` dulu
```

## Struktur

```
Cargo.toml        workspace Rust
crates/poe-log/   baca & parse Client.txt (event, sesi, run map, whisper trade)
crates/poe-item/  parse teks item hasil Ctrl+C / Ctrl+Alt+C
crates/poe-trade/ trade site resmi: cocokkan stat, query, rate limit
crates/poe-craft/ mod pool per base dari data RePoE (crafting)
src-tauri/        app Tauri (window, tray, log watcher, notifikasi, settings, riwayat SQLite, OAuth)
ui/               frontend Svelte + TypeScript + Vite
ui/public/tree/   data passive tree resmi GGG per versi
scripts/          script bantu (download data tree)
prototype/        eksperimen, contoh: tree-viewer.html
```

## Data skill tree

Data tree resmi GGG ada di `ui/public/tree/<versi>/data.json`
(sumber: https://github.com/grindinggear/poe2-skilltree-export).

```bash
npm run tree-update -- 1.0.0   # download versi lain dari repo GGG
npm run tree-data              # buat prototype/tree-data.js untuk prototype/tree-viewer.html
```

## Catatan ToS

Semua fitur bersifat read-only: membaca `Client.txt`, clipboard, dan API resmi GGG.
Aplikasi tidak membaca memory game, tidak inject apa pun, dan tidak mengautomasi input.
