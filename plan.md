# PoE2 Companion — Plan

Aplikasi desktop companion untuk Path of Exile 2, ditulis dengan Rust (Tauri 2).
Tujuan: satu aplikasi native yang ringan, menggabungkan trading, leveling, skill tree, dan
analitik sesi. Tool yang ada sekarang (Exiled Exchange 2, Sidekick, Lailloken UI, PoE Overlay II)
terpisah-pisah dan kebanyakan berbasis Electron/Overwolf.

## 1. Prinsip & batasan (ToS GGG)

Aplikasi hanya boleh:
- Membaca file log `Client.txt`.
- Membaca clipboard (teks item hasil Ctrl+C).
- Memanggil API resmi / publik GGG (trade, currency exchange, OAuth character, data tree).
- Mengirim **satu** aksi per satu tekan hotkey (misalnya satu chat command, atau satu Ctrl+C).

Aplikasi tidak boleh:
- Membaca atau menulis memory proses game.
- Inject DLL, hook rendering, atau memodifikasi file game.
- Automasi input (macro, multi-aksi per hotkey, auto-pickup, dan sejenisnya).

GGG tidak pernah menyetujui tool pihak ketiga secara resmi. Semua fitur harus tetap read-only.

## 2. Sumber data

| Sumber | Isi | Catatan |
|---|---|---|
| `Client.txt` | zone masuk, level up, whisper, kematian, player join/leave | Bisa sangat besar; tail dari posisi akhir file. Format bisa berubah tiap patch. |
| Clipboard | teks item (Ctrl+C / Ctrl+Alt+C) | Teks berbeda per bahasa client. MVP: hanya English. |
| Trade API (`pathofexile.com/api/trade2`) | search & fetch listing | Rate limit lewat header `X-Rate-Limit-*`. Wajib User-Agent yang jelas. |
| Currency Exchange API | rasio currency | Bisa diakses publik. |
| OAuth API resmi | character (realm `poe2`): equipment, inventory, passive | Endpoint stash hanya untuk PoE1. |
| `grindinggear/poe2-skilltree-export` | data passive tree + aset gambar | Resmi dari GGG. Rilis `1.0.0` (2026-12-11). |
| poe2db / ekstrak file game | mod, base item, tier | Untuk fase crafting. Perlu dicek lisensinya. |

## 3. Fitur

### A. Trading
- Price check overlay: hotkey memicu Ctrl+C, parse item, lalu search ke trade API.
  Tampilkan tier mod (T1, T2, ...), DPS/eDPS senjata, dan armour/evasion/ES.
- Panel trade masuk: daftar whisper beserta item dan harga. Tombol invite / trade / thanks / kick
  (satu klik = satu chat command).
- Notifikasi whisper ke HP lewat Discord webhook atau ntfy (berguna saat AFK).
- Tracker rasio currency dengan grafik historis.

### B. Leveling / campaign
- Zone tracker dengan catatan dan gambar layout per zone.
- Timer per act dan split ala speedrun, dibandingkan dengan personal best.
- Kalkulator XP penalty (level monster dibanding level karakter).
- Import PoB2 code, lalu checklist skill gem dan passive per level.
- Checklist ascendancy trial dan quest reward (spirit, +resistance).

### C. Endgame / mapping
- Map session tracker: durasi per map, jumlah kematian, profit per jam.
- Cek waystone: Ctrl+C waystone, tandai mod berbahaya sesuai profil build.
- Checklist atlas progress: tower, citadel, boss pinnacle.
- Statistik mechanic: breach, delirium, ritual, expedition.

### D. Passive skill tree viewer
Prototype sudah jalan: `prototype/tree-viewer.html` (lihat bagian 5, Fase 0).

- Render seluruh tree dari data resmi GGG (5.593 node, 2.046 group, 12 class).
  Node tanpa koneksi (socket khusus, notable dari jewel) disembunyikan.
- Pan / zoom, tooltip node (nama + stats), search node (highlight hasil).
- Alokasi node manual dengan penghitung poin, dan pathing otomatis ke node tujuan (BFS).
  Preview path saat hover, dan lepas node beserta cabang yang terputus.
- Ringkasan stat dari semua node yang dialokasikan.
- Import / export tree dari PoB2 code dan dari karakter (OAuth).
- Overlay "rencana per level": node mana yang diambil di level berapa.
- Tampilkan ascendancy tree per class.
- Diff dua tree (misalnya build sekarang vs build target).

### D2. Tracking skill player
Tree viewer dipakai juga untuk melacak perkembangan skill karakter player.

- Snapshot tree karakter dari OAuth character API (realm `poe2`, data `passives`).
  Snapshot diambil otomatis saat log mendeteksi level up, dan bisa diambil manual.
- Simpan snapshot di SQLite per karakter: waktu, level, node yang dialokasikan,
  ascendancy, dan skill gem yang terpasang.
- Timeline: geser slider level untuk melihat tree karakter di level tertentu (replay).
- Bandingkan tree aktual dengan rencana build (PoB2 code): node yang kurang, node yang
  menyimpang, dan saran node berikutnya menuju rencana.
- Riwayat respec: node yang dilepas di antara dua snapshot.
- Riwayat skill gem: kapan skill / support didapat dan diganti, serta level gem.
- Bisa melacak beberapa karakter sekaligus (misalnya karakter utama dan alt).
- Sumber real-time: log mencatat setiap passive yang diambil atau dilepas
  (`Successfully allocated passive skill id: ...`), dengan `id` yang sama dengan field `id`
  di data tree resmi. Tracking per level bisa jalan tanpa OAuth. OAuth tetap dipakai untuk
  snapshot lengkap (node yang diambil sebelum app terpasang, skill gem, gear).

### E. Karakter / build
- Login OAuth, ambil karakter, tampilkan gear, export ke PoB2.
- Diff gear: bandingkan item baru dengan item yang sedang dipakai.
- Cheat sheet mekanik boss.

### F. Utility
- Loot filter manager: download dan update NeverSink. Quick edit "hide base ini" dari item yang
  di-Ctrl+C.
- Death log (penyebab, lokasi) dan statistiknya.
- Hotkey chat command: `/hideout`, `/exit`, `/kingsmarch`.
- Riwayat chat yang bisa dicari.
- Dashboard analitik di SQLite: playtime, level per jam, profit per league.

### G. Crafting (fase lanjut)
- Viewer mod pool per base dan item level.
- Peluang hasil essence / omen.

## 4. Arsitektur

```
poe2-companion/
├── Cargo.toml                 # workspace
├── crates/
│   ├── poe-log/               # tail + parse Client.txt -> event
│   ├── poe-item/              # parse teks item dari clipboard
│   ├── poe-trade/             # client trade API + rate limiter
│   ├── poe-tree/              # load data tree, graph, pathing, decode PoB code
│   └── poe-store/             # SQLite (rusqlite): riwayat, analitik, snapshot tree karakter
├── src-tauri/                 # app Tauri: command, event, hotkey, tray, window overlay
├── ui/                        # frontend (Svelte + TypeScript + Vite)
│   └── tree/                  # renderer skill tree (Canvas 2D, upgrade ke WebGL bila perlu)
└── prototype/                 # eksperimen sekali pakai (contoh: tree-viewer.html)
```

Crate utama:
- `tauri` 2, `tauri-plugin-global-shortcut`, `tray-icon`
- `arboard` (clipboard), `enigo` (kirim Ctrl+C)
- `reqwest`, `governor` (rate limit), `tokio`
- `rusqlite`, `serde`, `serde_json`, `regex`
- `windows` (deteksi window game yang sedang fokus)

Alur event:
1. `poe-log` membaca baris baru `Client.txt` dan mengubahnya menjadi enum `LogEvent`
   (`ZoneEntered`, `LevelUp`, `Whisper`, `Death`, ...).
2. `src-tauri` meneruskan event ke frontend lewat `emit`, dan menyimpannya ke `poe-store`.
3. Frontend menampilkan panel / overlay sesuai event.

Overlay:
- Window transparan, always-on-top, click-through (`set_ignore_cursor_events`).
- Hanya tampil saat window game sedang fokus.
- Game harus mode windowed atau borderless (overlay tidak bisa di exclusive fullscreen).

## 5. Roadmap

### Fase 0 — Fondasi
- [x] Riset tool yang sudah ada dan sumber data.
- [x] Prototype viewer skill tree (`prototype/tree-viewer.html`).
- [x] Scaffold workspace Cargo + Tauri 2 + Svelte 5 (shell app dengan sidebar per fitur,
      command `app_info` sebagai contoh komunikasi Rust ke UI).
- [x] CI sederhana (GitHub Actions, `windows-latest`): `npm run check`, `cargo fmt`,
      `cargo clippy -D warnings`, `cargo test`.
- [x] Icon app dan README.

Catatan: crate di `crates/` dibuat saat fasenya dimulai (`poe-log` di Fase 1, dan seterusnya).
Build lokal memakai toolchain `x86_64-pc-windows-gnu` + MinGW. Linker memberi warning
`.rsrc merge failure: multiple non-default manifests`, tapi app tetap jalan normal.
Toolchain MSVC tidak memunculkan warning ini.

### Fase 1 — Log & leveling (tanpa network)
- [x] Window dibuka di monitor sekunder tanpa mengambil fokus dari game. Posisi terakhir
      diingat, dan monitor awal bisa dipilih di Settings.
- [x] `poe-log`: tail `Client.txt` (mulai dari 2 MB terakhir untuk memulihkan state),
      auto-detect lokasi instalasi (standalone + semua Steam library).
- [x] Parser event + unit test. Sampel test memakai nama palsu; log asli dicek lewat
      `cargo run -p poe-log --example summarize` (hanya menampilkan jumlah per event).
- [x] Halaman Leveling: karakter, area + area level, death per sesi, feed aktivitas,
      passive yang tercatat di log.
- [x] Waktu per act: hanya waktu di dalam game (berhenti di baris log terakhir saat game
      ditutup), level karakter saat masuk act. Act dibaca dari area id `G<act>_...`.
- [x] Death log: waktu, area, area level, level karakter.
- [x] Halaman Trade: daftar whisper, permintaan trade (item, harga, stash tab, posisi), tombol
      salin `/invite`, `/tradewith`, `/kick`, dan balas.
- [x] Notifikasi whisper ke HP lewat Discord webhook / ntfy. Mode: selalu, saat game tidak
      fokus atau AFK, atau hanya AFK. Whisper lama dari backlog tidak dikirim.
- [x] Tray icon: tombol close menyembunyikan app ke tray (bisa dimatikan), menu Tampilkan/Keluar.
- [x] Hotkey global untuk tampil/sembunyi window (default `Ctrl+Shift+F12`, bisa diganti atau
      dimatikan di Settings; wajib pakai modifier supaya tidak mengambil tombol game).
- [x] Split per act dibandingkan personal best: kolom PB di tabel waktu per act (lihat Fase 4).

Format log PoE2 yang dipakai (dicek di log asli, Des 2026):
- Zone: `Generating level N area "ID" with seed S` (DEBUG), lalu `[SCENE] Set Source [Nama]`.
  Tidak ada baris "You have entered" seperti PoE1.
- Level / death: `: Nama (Class) is now level N`, `: Nama has been slain.`
- Passive: `Successfully allocated passive skill id: <node id>, name: <nama>`, dan
  `Successfully unallocated ...`. Node bisa tercatat dua kali (kemungkinan weapon set 1 dan 2).
- Chat: prefix `#` global, `$` trade, `%` party, `&` guild, `@From` / `@To` whisper.

### Fase 2 — Skill tree
- [x] Model tree di frontend (`ui/src/lib/tree/model.ts`): load `data.json`, graph, pathing BFS,
      search, ringkasan stat. Crate Rust `poe-tree` baru dibuat saat dibutuhkan backend
      (decode PoB2 code, snapshot OAuth).
- [x] Halaman Skill Tree (port dari prototype, Canvas 2D): pan/zoom, tooltip, search, alokasi
      dengan preview path, penghitung poin. Rencana disimpan di localStorage.
- [x] Tracking dari log: node yang tercatat diambil diberi cincin hijau, tombol "Pakai class
      dari log", progress vs rencana, saran node berikutnya, dan node di luar rencana.
- [x] Data tree satu salinan di `ui/public/tree/<versi>/data.json`; update dengan
      `npm run tree-update -- <tag>`.
- [x] Icon node dari atlas resmi (`assets/skills*.webp` di repo export GGG, diunduh oleh
      `npm run tree-update`): icon terang untuk node yang diambil, gelap untuk sisanya, muncul saat
      zoom cukup dekat. Node tanpa icon di atlas tetap lingkaran berwarna.
- [x] Alokasi ascendancy (pilih ascendancy, path dari start ascendancy, hitung x/8 poin) dan
      pilihan atribut per node (klik kanan: Str/Dex/Int), ikut tersimpan, di-import dan di-export PoB2.
- [x] Import PoB2 code atau link pobb.in / pastebin.com sebagai rencana (pilih spec kalau
      build punya beberapa tree). Link diambil lewat backend karena CORS.
- [x] Export rencana ke PoB2 code (Fase 5).
- [x] Urutan poin rencana: daftar node sesuai urutan klik, yang sudah diambil (log) dicoret.
      Level pasti tidak bisa dihitung dari rencana saja karena poin quest berbeda per karakter.

### Fase 3 — Price check
- [x] `poe-item`: parser teks item English, format Ctrl+C dan Ctrl+Alt+C (nama affix, tier,
      range roll, mod hybrid), DPS senjata, defence, syarat, flag. Diuji dengan fixture sendiri
      dan 32 contoh item dari test Exiled Exchange 2.
- [x] Watcher clipboard berbasis event Windows (tanpa polling). Hanya teks item yang disimpan.
- [x] Halaman Price Check: mod per jenis, tier berwarna, bar kualitas roll, DPS, tempel teks manual.
- [x] `poe-trade`: cocokkan stat item ke id trade (tanpa `+`, varian `(Local)` untuk senjata/armour,
      reduced/less dinegasikan), query default (min 90% nilai item, implicit/rune/enchant mati),
      search + fetch 10 termurah. Rate limiter mengikuti header `X-Rate-Limit-*`, termasuk request
      dari browser di IP yang sama, dan `Retry-After`.
- [x] Panel harga: pilih league (challenge league dulu), centang/ubah min filter, cari otomatis
      saat item di-copy, salin whisper dan link trade site. Data stat/base trade di-cache 24 jam.
- [x] Currency dan item stackable lewat bulk exchange trade site: harga khas = median 10
      penawaran termurah (penawaran umpan 1:1 tidak ikut menentukan), nilai satu stack, pilih
      bayar dengan exalted / divine / chaos.
- [x] Pseudo stat: total elemental resistance, total life, total mana, total Str/Dex/Int.
      Kalau total menjumlah 2+ baris, total aktif dan baris-barisnya dimatikan.
- [x] Filter item level dan quality minimum (`type_filters`).
- [~] Overlay di atas game: tidak dikerjakan (keputusan 2026-12-22). Overlay always-on-top di
      monitor game bisa mengganggu saat main; hasil price check tetap di window app di monitor kedua.

### Fase 4 — Mapping & analitik
- [x] Map session tracker dari `Client.txt` (`MapRun` di `poe-log`): satu run = satu instance
      map (id + seed sama), termasuk balik lewat portal. Waktu di dalam map tanpa hideout,
      jumlah masuk, death. Halaman Mapping: map sekarang (waktu live), ringkasan (median,
      map/jam, persen waktu di dalam map), riwayat run.
- [x] Profit per jam: nilai loot diisi manual per run map (Exalted Orb, kolom `loot` di
      `map_runs`). Halaman Mapping: loot/jam, rata-rata per map, total. Biaya waystone belum
      dikurangi.
- [x] Cek waystone: daftar teks mod yang dihindari (diatur sendiri, disimpan lokal). Mod
      waystone yang cocok ditandai merah di Price Check.
- [x] Riwayat jangka panjang di SQLite (`history.sqlite` di app data): map run, level up,
      death, menit aktif. Insert idempoten, jadi baca ulang backlog tidak dobel. Dashboard:
      angka total + grafik per hari (waktu aktif, map, death) untuk 14/30/90 hari, plus tabel.
- [x] Split per act vs personal best: tabel `act_times` (waktu per act per karakter, tidak
      pernah turun), PB = act tercepat yang sudah selesai.

### Fase 5 — Akun, build & tracking skill
- [x] OAuth (authorization code + PKCE S256, public client) ke API resmi, karakter realm `poe2`
      (`GET /character/poe2`, `/character/poe2/<nama>`, scope `account:profile account:characters`).
      Catatan: GGG sedang tidak menerima pendaftaran aplikasi baru, jadi client id diisi sendiri
      di halaman Karakter; tanpa client id fitur ini mati. Token di `account.json` (app data),
      refresh otomatis. Belum dites live karena belum ada client id.
- [x] Tampilkan gear, skill, dan tree karakter dari akun; tree bisa dibuka di Skill Tree.
- [x] Export ke PoB2 dari Skill Tree: rencana, passive dari log, atau set yang sedang ditandai
      (hanya passive tree; ascendancy, gear, dan gem belum).
- [x] Snapshot tree per level: setiap alokasi/lepas passive disimpan di SQLite
      (`passive_events`) dengan karakter dan level saat itu, lalu di-replay per level.
- [x] Snapshot skill gem per level lewat OAuth: setiap detail karakter dibuka, skill + support +
      passive disimpan per level (`character_snapshots`), bisa dibuka di Skill Tree. Log sendiri
      tidak mencatat gem.
- [x] Timeline per level (slider, node diambil/dilepas, buka di Skill Tree) dan riwayat respec.
- [x] Bandingkan tree aktual dengan rencana, plus node berikutnya yang bisa diambil
      (sudah dari Fase 2, sekarang juga untuk snapshot level dan karakter akun).

### Fase 6 — Crafting (opsional)
- [x] Data mod pool: crate `poe-craft` membaca `mods` dan `base_items` RePoE
      (repoe-fork.github.io/poe2), diunduh sekali seminggu ke cache app. Prefix/suffix per base,
      dikelompokkan per mod group, tier 1 = terbaik.
- [x] Viewer: halaman Crafting, pilih base + item level + rarity; semua family dengan tier yang
      bisa muncul di ilvl itu, dan peluang tiap family untuk mod berikutnya. Bisa isi otomatis
      dari item yang di-copy (cocokkan nama affix atau teks mod).
- [x] Kalkulator peluang: tambah 1 mod (Exalted/Regal/Augmentation, dengan level mod minimum
      untuk greater/perfect orb) dan Chaos Orb, target beberapa mod dengan tier minimum,
      rata-rata percobaan, peluang dalam 10 percobaan.
      Batasan: data game PoE2 hanya punya bobot 0/1, jadi semua tier dihitung sama. Hasilnya
      perkiraan dan ditandai begitu di UI.
- [x] Mod desecrated (domain `desecrated` RePoE) per base, daftar terpisah di halaman Crafting.
      Tidak ikut hitungan peluang orb, tapi yang sudah ada tetap memakai slot affix.
- [ ] Bobot asli (kalau suatu saat ada sumber yang bisa dipakai), essence item (RePoE PoE2 hanya
      punya essence monster), omen.

### Fase 7 — Build guide dari file `.build`
- [x] Import file `.build` (JSON export situs build seperti Mobalytics: passive per id node,
      skill + support, gear target per slot dengan rentang level). File disimpan apa adanya di
      `<app data>/builds`; nama sama = diganti. File tidak di-commit ke repo.
- [x] Halaman Build Guide: pilih build, filter level (default level karakter dari log), skill +
      support (nama gem dari `base_items` RePoE), gear per slot dengan mod target, ringkasan
      passive (tree utama, weapon set 1/2, ascendancy, keystone, notable). Link guide dibuka
      di browser (hanya link https dari file yang tersimpan).
- [x] "Buka di Skill Tree": passive jadi rencana, ascendancy otomatis, node weapon set diberi
      badge 1/2. Pilihan Str/Dex/Int node atribut tidak ada di file.
- [x] Gear ke Crafting: buka mod pool base itu.
- [x] Icon dari game: gem dan support (art inventory dari RePoE, `visual_identity`), base gear,
      dan node passive (atlas tree yang sama dengan Skill Tree). Gambar RePoE dimuat langsung
      dari repoe-fork.github.io (diizinkan di CSP).

## 6. Risiko

- Format `Client.txt` dan teks item bisa berubah setiap patch. Mitigasi: parser berbasis regex
  yang mudah diupdate, plus test dengan sampel log per versi.
- Trade API bisa kena rate limit atau diblok. Mitigasi: hormati header rate limit, cache hasil.
- Data tree berubah setiap league. Mitigasi: versi data disimpan per folder (`tree/1.0.0/`), dan
  app bisa download versi baru dari repo GGG.
- Client non-English memakai teks berbeda. Mitigasi: MVP English dulu, tabel terjemahan nanti.

## 7. Referensi

- Data tree resmi: https://github.com/grindinggear/poe2-skilltree-export
- Developer API GGG: https://www.pathofexile.com/developer/docs
- Terms of Use: https://www.pathofexile.com/legal/terms-of-use-and-privacy-policy
- Tool pembanding: Exiled Exchange 2, Sidekick, Lailloken UI, PoE Overlay II, Path of Building 2
