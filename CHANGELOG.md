# Changelog

## [Unreleased]

## [0.3.0] - 2026-12-18

### Added

- `dflog update` to check for a new version
- Typst renderer for log exports (`dflog export -f typst` or `dflog export -o <name>.typ`)

## [0.2.0] - 2026-11-23

### Added

- Shell autocomplete script and value hints

### Fixed

- Reworded help messages
- Added missing help descriptions for CLI options on `dflog export`

## [0.1.0] - 2026-11-20

First public release. Its core features are:

- Initializing a new case workspace (`dflog init`)
- Logging command executions (`dflog run`)
- Logging external changes to case files (`dflog record`)
- Verifying the log integrity (`dflog verify`)
- Exporting the log as text, Markdown or HTML (`dflog export`)

Windows support is experimental and hasn't been fully verified yet.
