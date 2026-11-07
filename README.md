# deka

deka is a UI library for Rust desktop applications and the browser: components are Rust
functions, state is signals, and markup lives in `view!`.

youtube video overview:

[![deka - comparison between electron, tauri and cpp](https://img.youtube.com/vi/m_iv23GFlnw/0.jpg)](https://www.youtube.com/watch?v=m_iv23GFlnw)

## Quick links

- **Homepage:** https://deka.gg
- **Tour:** https://deka.gg/tour
- **Documentation:** https://deka.gg/docs
- **Releases:** https://github.com/dekaruntime/deka/releases

## Repository layout

- `crates/` — the deka-ui crates (library, macros, core model, renderer, `cargo deka`, tour).
- `vendor/` — deka's published forks of vello_gpu, vello_gpu_shaders and rfd.
- `docs/rust-ui/` — library documentation.
- `scripts/` — build and test helpers for the tour, hot reload and components.
- `tests/rust-ui/` — markup diagnostic fixtures.

See [REPO.md](REPO.md) for the crate map.

## Getting started

```bash
cargo run --release --locked -p deka-ui --example tour-counter
./scripts/test-rust-ui.sh
```

See [TESTING.md](TESTING.md) and [docs/rust-ui/development.mdx](docs/rust-ui/development.mdx).

## Useful docs

- [`TESTING.md`](./TESTING.md) — How the test suites are run.
- [`PUBLISH.md`](./PUBLISH.md) and [`RELEASE.md`](./RELEASE.md) — The release pipeline.

DekaScript, deka's former language, retired in deka#1470 (0.61.0 was its last release).
