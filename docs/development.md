# Developing Restarilo

Start with the [build prerequisites](../README.md#getting-started) and see the [testing guide](testing.md) for fixtures and manual checks.

## Run locally

```bash
npm ci
npm run tauri dev
```

## Build (Linux)

```bash
npm run tauri build
```

Binary: `src-tauri/target/release/restarilo`

## Cross-compile Windows (from Arch)

```bash
sudo pacman -S llvm lld
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc
```

Binary: `src-tauri/target/x86_64-pc-windows-msvc/release/restarilo.exe`

## License

Copyright 2026 Andreas Loosen. Andreas Loosen is the sole developer and rights holder of the original restarilo source code. He developed it with assistance from licensed large language models (LLMs).

The original project code is licensed under the [Apache License 2.0](../LICENSE). Third-party components and assets retain their respective licenses and notices.

## Icons (Tabler)

Listing, tree, and action icons are [Tabler Icons](https://github.com/tabler/tabler-icons) (outline), MIT License, Copyright (c) 2020-2026 Paweł Kuna. SVG sources and `LICENSE` / `NOTICE` live under `src/icons/tabler/`; the same license texts are copied into `public/licenses/tabler-icons/` for distributions (`dist/licenses/…` after `npm run build`).
