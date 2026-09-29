# Contributing

Please open an issue before a large change. Small fixes can go directly to a
pull request. Include the problem, the resulting behavior and how you checked it.
Keep each change focused, and keep UI labels concise in all four languages.

## Development

Windows 10/11 x64 is the supported desktop target. Run `scripts/bootstrap.ps1`
to place the GNU Rust toolchain and compiler inside `.tools/`, then
`scripts/build.ps1 -Test`. No global PATH changes are made. If Rust/MSVC are
already installed, use `scripts/build.ps1 -UseSystemToolchain -Test` instead.
The pinned compiler is declared in `rust-toolchain.toml`; Python is optional
for example packaging and asset maintenance, not needed to run the application.

Before submitting:

```powershell
. .\scripts\env.ps1
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --release --locked
```

Changes to decoding require malformed-input and round-trip checks. Keep v1 DNA
compatible; new semantics require a format version. Budgets count complete files,
including headers, checksums and image-specific dictionaries. Do not add network
calls, downloaded models, telemetry or hidden original-image dependencies.

Do not commit `.tools`, `target`, `dist`, personal settings, credentials or private
images. Keep research results separate from claims: state the protocol and show
negative cases. A synthetic metric is not human preference or recognition.

Contributions are licensed under the project's MIT License. Third-party material
must retain its applicable license and attribution.
