# Deka repository guide

deka is a UI library for Rust applications (APS 74), published on crates.io as
`deka-ui`. DekaScript (the language, its compiler and VM, the legacy V8 CLI, packages,
registry and the corpus gate) retired in deka#1470; 0.61.0 was its last release, and
git history keeps the code.

## Workspace

| Path | Package | Responsibility |
| --- | --- | --- |
| `crates/deka_ui` | `deka-ui` | The library users install: components, signals, `view!`, launch, browser build |
| `crates/deka_ui_macros` | `deka-ui-macros` | `#[component]` and `view!` |
| `crates/deka_native_ir` | `deka-ui-core` | Node and style model shared by the renderer and the library |
| `crates/deka_native_ui` | `deka-ui-native` | Layout, text, scene generation, animation and the desktop window |
| `crates/deka_ui_dev` | `deka-ui-dev` | The `cargo deka` subcommand (`cargo deka dev`, hot reload) |
| `crates/deka_ui_tour` | `deka-ui-tour` | The compiled browser tour |
| `vendor/vello_gpu`, `vendor/vello_gpu_shaders`, `vendor/rfd` | `deka-vello-gpu`, `deka-vello-gpu-shaders`, `deka-rfd` | deka's published forks, imported under their upstream names |

## Build and validate

```sh
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets --all-features
./scripts/test-rust-ui.sh
```

The CI workflow (`.github/workflows/vm-experiment.yml`, called by `ci.yml`) lists every
gate; [TESTING.md](TESTING.md) explains them. Development tooling is in
[docs/rust-ui/development.mdx](docs/rust-ui/development.mdx).

## Releases

[RELEASE.md](RELEASE.md), [PUBLISH.md](PUBLISH.md) and [VERSIONING.md](VERSIONING.md)
describe the canary and promotion workflows as they stood for DekaScript; they have not
been reworked for deka-ui yet (deka#1470 lists what they still build). The deka-ui crates
publish through `.github/workflows/publish-crates.yml`.

Agents submit PRs; humans own merge and promotion.
