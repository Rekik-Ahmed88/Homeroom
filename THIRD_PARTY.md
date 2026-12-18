# Third-party material

- **Rune** (`rune`, `rune-notify` and its crates), MIT, © 2026 Anomaly: https://github.com/anomalyco/rune. Its dependencies are listed in `Cargo.lock`.
- **Figtree** and **Fraunces** fonts (`assets/fonts/`), SIL Open Font License 1.1, © 2022 The Figtree Project Authors, © 2020 The Fraunces Project Authors. The fonts are embedded unmodified; the licence text is `assets/fonts/OFL.txt`.
- **Lucide** icons (`src/icons_data.rs`, from `lucide-react` 0.510.0), ISC licence, © Lucide Contributors (portions © Cole Bemis 2013-2022, MIT): https://lucide.dev/license.
- **LAN sync crates** (see `Cargo.lock`): `x25519-dalek` and `curve25519-dalek` (BSD-3-Clause, © dalek-cryptography), `chacha20poly1305`, `chacha20`, `poly1305`, `hkdf`, `hmac`, `sha2`, `getrandom` (MIT OR Apache-2.0, © RustCrypto Developers / the Rust Project Developers), `if-addrs` (MIT OR BSD-3-Clause, © Messense Lv and contributors).
- **QR code**: `qrcode` (MIT OR Apache-2.0, © kennytm); the Android app reads the code with `rqrr` (MIT, © WanzenBug) and its dependencies (also used by tests).
