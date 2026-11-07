# Testing deka

deka is the deka-ui crates (see [REPO.md](REPO.md)). The CI workflow
`.github/workflows/vm-experiment.yml` (called by `ci.yml`, whose **Rust tests** job is the
required check) runs every gate below; run its commands locally before you push.

DekaScript's suites (the VM and compiler tests, `./run.sh`, the corpus gate,
`tools/deka-package`, the legacy CLI tests and `deka test`) retired with it in deka#1470.

## Before a PR is pushed

```sh
cargo check --locked --workspace --all-targets
cargo clippy --locked --workspace --all-targets --all-features
./scripts/test-rust-ui.sh
```

Run targeted behavioral tests for the change. Demonstrate that a regression test fails
when the fix is removed. Do not replace assertions with snapshots of source strings or
allow a skipped/empty run to masquerade as validation.

`cargo test -p deka-ui` fails without both `tour,web` features; `./scripts/test-rust-ui.sh`
runs the full headless suite with them.

## Tour parity with the DekaScript originals

`crates/deka_ui/tests/tour_parity.rs` checks all 27 Rust tour lessons against
`crates/deka_ui/tests/tour_reference/`: the retained tree the DekaScript VM produced for each
original lesson at every compared frame, in three configurations and two histories,
recorded before the VM left the workspace while the live comparison still passed.
See [docs/rust-ui/tour-parity.mdx](docs/rust-ui/tour-parity.mdx).

## Markup diagnostics

The Rust UI macro diagnostic test uses a separate workspace and lockfile at
`crates/deka_ui_macros/tests/ui/Cargo.toml`. The harness runs `cargo fetch
--locked` for that manifest's locked dependencies and needs network access on a
cold cache. It then runs release-mode, locked, offline compile-fail checks; fetching the root workspace alone does not prepare them.
Dependency preparation failures and checks with no compiler errors report the
nested Cargo output. Each case keeps stdout (`.jsonl`) and stderr (`.stderr`)
under `.target/ui-diagnostics/` for inspection.

## Hot reload

`python3 scripts/rust-ui-hot-reload/check.py` drives `cargo deka dev` headlessly against a
real edit, and `scripts/rust-ui-hot-reload/release.py` proves release builds carry none
of it. See [docs/rust-ui/development.mdx](docs/rust-ui/development.mdx).

## Browser evidence

The producer CI runs `scripts/rust-tour-browser/check.mjs` against the built
production tour and a separate `web-test` fixture in headless Chromium. It
exercises all 27 shared lesson histories, actual canvas pixels and input, plus
stop cleanup. The shipped bundle ignores `?inspect` and `deka:clock`.
CI also compares sha256 of two complete rebuilt packages
(`scripts/compare-rust-tour.py`). The website separately tests source/navigation,
artifact integrity, recovery, focus, themes and responsive layout. The Rust tour shows read-only
repository source beside a precompiled wasm result; no compiler or interpreter runs in it.
Browser screenshots complement semantic assertions;
they do not prove native platform input, menus, accessibility or packaging.

## Native window events

Native accessibility/window ingress also has a main-thread winit test executable:

```sh
cargo test --locked --release -p deka-ui-native --features gpu --test native_events
```

It compiles the production window module, creates invisible OS windows, and
calls the real winit application handlers. A custom harness is required because
macOS winit cannot run on libtest worker threads. It does not enable VoiceOver,
show windows, or attach debugging/profiling tools. Linux without a display emits
a loud skip reason; a native display host fails on setup errors.
