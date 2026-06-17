# Task Tracker (todo.md) 📋

## Setup & Scaffolding
- [x] Initialize project structure with `onpkg`
- [x] Configure dependencies (`walkdir`, `rayon`, `dialoguer`, `colored`, `home`)
- [x] Integrate project with parent Cargo workspace

## Core Implementation
- [x] Create cache specification layout and global targets (`src/cache.rs`)
- [x] Build parallel scanning logic using WalkDir & Rayon (`src/cache.rs`)
- [x] Build local workspace deep project cache scanner with pruning rules (`src/project_scan.rs`)
- [x] Implement CLI parser and subcommand routing using Clap (`src/main.rs`)
- [x] Implement time cutoff parsing and size formatting (`src/utils.rs`)
- [x] Resolve permission locks during clean of read-only dirs (`src/cache.rs`)

## Verification & Testing
- [x] Verify compilation using `cargo check`
- [x] Test global cache scanning locally (reclaimed 11.47 GB scan output verification)
- [x] Test workspace scanning (verified scanning parent project directory works)
- [x] Final synchronization and update of docs
