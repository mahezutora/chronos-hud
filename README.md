# Chronos HUD

Widget overlay **Timer & Stopwatch** berbasis **Rust + GTK4 + `gtk4-layer-shell`** untuk **CachyOS (Wayland: KDE Plasma 6 / Hyprland)**. Dirancang tetap terlihat di layar paling atas bahkan saat bermain game fullscreen, tanpa mencuri fokus keyboard.

## Fitur Utama

- **Countdown Timer**: Input jam/menit/detik, quick preset (`1m`, `5m`, `10m`, `15m`, `25m`, `30m`, `45m`, `1h`), tombol `+1m` / `+5m`, label kustom, dan mode *auto-loop*.
- **Stopwatch**: Start/pause akurat (berbasis `std::time::Instant`, bebas drift), catat *lap* beserta *split time* & *total time*.
- **Alarm Andal (PipeWire)**:
  - 3 suara alarm *built-in* hasil sintesis WAV otomatis (`Chime`, `Beep`, `Radar`) di `~/.cache/chronos-hud/`.
  - Dukungan suara sistem KDE/Freedesktop dan file audio kustom (`.wav`, `.ogg`, `.oga`, `.mp3`, `.flac`).
  - Pengatur volume, *repeat until stopped*, dan notifikasi desktop (`notify-send`).
- **Wayland Overlay Di Atas Game Fullscreen**:
  - Menggunakan protokol `zwlr_layer_shell_v1` pada **`Layer::Overlay`** dan **`KeyboardMode::None`**.
  - **Click-Through (Gaming Lock)**: klik mouse tembus langsung ke game di belakang overlay.
  - 6 pilihan posisi *anchor*, margin X/Y, pemilihan monitor, ukuran font (16–160 px), opasitas (25–100%, memengaruhi angka), 5 tema warna teks, opsi milidetik, *progress bar*, dan tombol cepat (keduanya mati secara default).
- **Tampilan Steam-style**: overlay hanya menampilkan angka, tanpa background, border, atau tombol. Background muncul hanya saat alarm berbunyi.
- **Konfigurasi Otomatis**: Tersimpan di `~/.config/chronos-hud/config.json`.

## Dependensi Sistem (CachyOS / Arch)

```bash
sudo pacman -S rust gtk4 gtk4-layer-shell pipewire libnotify
```

## Build & Jalankan

```bash
cd ~/Projects/chronos-hud
cargo test
cargo build --release
ln -sf ~/Projects/chronos-hud/target/release/chronos-hud ~/.local/bin/chronos-hud
```

Menjalankan aplikasi:

```bash
chronos-hud               # Buka control panel + overlay HUD
chronos-hud --overlay-only # Mulai dengan overlay saja
```

## Tips Gaming Fullscreen

1. Di tab **Overlay**, pastikan **Layer Mode** diset ke **Overlay (Di Atas Game Fullscreen)**.
2. Atur posisi, ukuran font, dan opasitas sesuai selera agar jelas tapi tidak mengganggu HUD game.
3. Aktifkan **Click-Through (Gaming Lock)** lalu tutup jendela kontrol — overlay akan tetap tampil di atas game dan semua klik mouse langsung masuk ke game.
4. Untuk membuka kembali jendela kontrol atau mematikan alarm saat *Click-Through* aktif, cukup jalankan ulang **`Chronos HUD`** dari launcher KDE atau ketik `chronos-hud` di terminal (aplikasi bersifat *single-instance*, jadi akan langsung memunculkan jendela kontrol yang sedang berjalan).
