# Product Requirements Document (PRD) 🚀

## Project Overview
`dustoff` is a fast, safe, and modern developer cache cleaner CLI tool written in Rust. It helps developers keep their development environments clean by scanning and deleting unused package manager caches and local project build directories (like `target/` and `node_modules/`).

## Core Features & Scope
- [x] **Global Cache Scanning**: Scan standard caches (Cargo, npm, Bun, Yarn, pnpm, pip, Go modules, Gradle, Maven).
- [x] **Project-level Scanning**: Scan recursive paths (e.g. workspace folders) for `target/`, `node_modules/`, and `.venv/` directories.
- [x] **Fast Parallel Calculation**: Uses Rayon to compute folder sizes and numbers of files in parallel.
- [x] **Safe Deletion**: Prevents accidental deletion via confirmation prompts and `--dry-run` previews.
- [x] **Time Cutoff Filtering**: Supports cleaning files older than a user-specified duration (e.g., `--older-than 7d`).
- [x] **Force Permission Unlock**: Safely handles read-only caches (such as Go modules) by unlocking write access prior to removal.

## Success Metrics
- Performance: Scan gigabytes of files across hundreds of project folders in under 5 seconds.
- Safety: Ensure zero data corruption or deletion of non-cache files.

## Future Scope (Out of Scope)
- Automatic system-level junk cleaning (BleachBit territory).
- Automatic periodic cleaning daemon/service.
