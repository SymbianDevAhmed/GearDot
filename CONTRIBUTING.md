# 🤝 Contributing

GearDot is maintained by its owner. Bug reports, device reports and pull requests are welcome; for a larger change, open an issue first.

## Development
- Use Rust 1.99 or later with the MSVC toolchain on Windows. Build the bundled device probe with MinGW-w64 (`g++` and `windres` on PATH).
- Keep device-specific HID logic separate from the UI and domain model.
- Use the shared BatterySource trait and factory rather than duplicating protocol calls.
- Preserve the existing UI conventions, local-data design and device identity checks.
- Add tests for changes to report parsing, alert policy, settings or history calculations.

## Quality checks

```powershell
cargo fmt -- --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets
```

If dependency changes are intentional, regenerate Cargo.lock and review the diff. Ordinary CI does not publish executables. The manually selected release workflow builds and packages the app only when the owner is ready.

Run `BUILD.cmd` on Windows to build the application and its bundled device probe together.

## Reporting a bug

Include the app version, Windows version, device model/connection type, reproduction steps, expected and observed result. The logs folder opens from **Diagnostics**. Review any material before sharing it; omit personal paths, USB serial numbers or unrelated system data.

## Hardware support

See [Adding device support](docs/adding-devices.md) for the adapter contract and validation expectations.
