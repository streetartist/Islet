# Contributing to Islet

English · [简体中文](CONTRIBUTING.zh-CN.md)

Small, reproducible changes are easiest to review. Start by running the example closest to the problem. For native code, use the current backend’s toolchain described in the [README](README.md). For site changes, start with Node.js and npm in the [site guide](website/README.md).

## Report an issue

1. Include the Islet commit, `rustc -Vv` output, OS and version, display scale and the smallest program that reproduces the problem.
2. List the exact steps, expected result and observed result. For a text bug include a short public sample and the font. For a rendering bug include the driver, a screenshot and the result of trying `.hardware(false)` on the root window.
3. Remove private paths, messages, data, credentials and unrelated desktop content before attaching a trace.

## Send a change

Work on a topic branch. Keep framework changes, generated files and unrelated formatting separate. Add a test for changed behavior. When the UI changes, check keyboard navigation, both themes and at least two display scales.

```powershell
cargo build --locked --release --workspace --all-targets
cargo test --locked --release --workspace --all-targets
node scripts/check-snippets.mjs
cargo doc --locked --no-deps -p islet-ui
```

For performance changes, run `cargo run --release --locked -p islet-ui --example performance` before and after on the same machine. Include the sample count and what the timer covers. Report CPU work, submission time and frame intervals separately.

When a public API changes, update the examples and the Chinese and English guides together. Include the commands you ran and mention any tests you could not run. Keep third-party notices for new dependencies and assets.
