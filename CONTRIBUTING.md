# Contributing to PowerSauce

First off, thank you for considering contributing to PowerSauce! It's people like you that make PowerSauce such a great tool.

## How Can I Contribute?

### Reporting Bugs

- Use the GitHub Issue Tracker.
- Describe the bug and include steps to reproduce.
- Note your hardware (CPU, Battery) and Ubuntu version.

### Suggesting Enhancements

- Open a GitHub Issue to discuss your idea.
- Focus on performance, aesthetics, or user experience.

### Code Contributions

1. Fork the repository.
2. Create a new branch (`git checkout -b feature/amazing-feature`).
3. Make your changes.
4. Ensure tests pass (`cargo test --all-features`).
5. Commit your changes (`git commit -m 'Add some amazing feature'`).
6. Push to the branch (`git push origin feature/amazing-feature`).
7. Open a Pull Request.

## Code of Conduct

This project follows the Contributor Covenant Code of Conduct. By participating, you agree to
uphold it. See `CODE_OF_CONDUCT.md`.

## Security

To report security issues, please follow `SECURITY.md` and avoid public disclosure.

## Development Environment


You'll need:

- Rust (latest stable)
- `pkg-config`, `libgtk-4-dev`, `libgraphene-1.0-dev`, `libdbus-1-dev`
- Docker (optional, for building the AppImage)

## Coding Standards

- Run `cargo fmt` before committing.
- Follow standard Rust naming conventions.
- Document any new public functions or modules.
