# Repository Guidelines

## Project Structure

- `core/src/`: shared `no_std` Rust code for TOTP, vaults, and the device sync protocol.
- `companion/src/`: AstroBox WASI plugin for imports and device management. Plugin metadata, WIT bindings, and the icon catalog live under `companion/`.
- `watch/bandtotp/`: Canopus module, Aeris UI, DevBox config, and watch assets. Keep the source directory name distinct from the installed module ID, `bandauth`. Pinned SDKs live in `vendor/` within this directory.
- `design/icon/`: launcher artwork and export notes.

## Build and Development

Run from the repository root unless the command changes directories:

```sh
cargo test --manifest-path core/Cargo.toml
(cd companion && cargo test --target "$(rustc -vV | sed -n 's/^host: //p')")
(cd companion && cargo build --release --target wasm32-wasip2)
cargo aeris-devbox watch/bandtotp/aeris.config.toml
(cd watch/bandtotp && ./build-release.sh band10pro && ./build-release.sh band11)
```

The test commands run on the host; the plugin defaults to WASI, so its tests need the target override. DevBox previews the UI; the release script packages each device separately. See `README.md` for pinned toolchain prerequisites and release version updates.

## Coding Style

Follow standard Rust formatting with `rustfmt` and four-space indentation. Use `snake_case` for modules and functions, `PascalCase` for types, and `SCREAMING_SNAKE_CASE` for constants. Keep shared protocol changes in `core/`; use existing Aeris viewport and safe-area helpers for watch layouts.

## Testing

Keep Rust unit tests alongside their implementation in `#[cfg(test)]` modules. Name tests for the behavior they exercise, such as `steam_and_custom_period`. For watch UI changes, check both layouts in DevBox. Verify native startup and sync on Band 10 Pro `3.101.043` and Band 11 `4.100.179`; REDMI Watch 6 is preview-only.

## Commits and Pull Requests

Use short, imperative subjects, as in `Fix BandAuth native clock startup on Band 11`. Keep changes focused. In PRs, explain the motivation, link related issues when available, and note the devices or firmware tested. Include DevBox or device screenshots for visible changes. Never commit real TOTP seeds, import backups, or screenshots containing live codes.
