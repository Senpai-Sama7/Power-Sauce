# Changelog

All notable changes to this project will be documented in this file.

## [0.1.0] - 2026-01-27

### Added

- Initial release of PowerSauce.
- CLI, TUI, and GUI interfaces.
- power-profiles-daemon integration for profile switching.
- amd-pstate-epp driver support and monitoring.
- Hysteresis scheduler to prevent profile thrashing.
- Docker-based AppImage packaging pipeline.
- Test helpers for mocking sysfs and D-Bus.
- GitHub Actions CI workflow.

### Fixed

- Robust D-Bus error handling when the daemon is unavailable.
- Atomic status fetching in UIs for better responsiveness.
- GUI synchronization with external profile changes.
