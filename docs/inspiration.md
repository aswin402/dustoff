# Inspiration 💡

## The Problem
As developers, our local storage gets eaten up silently by build artifacts, cache files, and dependency packages. Every time we build a project or download packages, new files are written to disk:
* Rust compile caches (`target/`) grow indefinitely with build objects.
* Node.js dependencies (`node_modules/`) duplicate package trees across dozens of projects.
* Python virtual environments (`.venv/`) store packages redundantly.
* Global caches (`~/.npm`, `~/.cargo`, `~/.bun/install/cache`) accumulate old package versions and metadata that are never cleaned up automatically.

This results in developers regularly losing 50GB to 200GB+ of local SSD space, leading to system lag and "Disk Full" errors.

## The Gap in Current Tooling
When looking at solutions to clean up developer systems, there are two extremes:
1. **General System Cleaners** (e.g., *BleachBit*, *Stacer*): These are excellent for browser cookies, OS-level logs, trash, and system-wide caches. However, they **do not understand developer environments**. They won't touch your Cargo registries, Bun caches, Go modules, or local project build artifacts.
2. **Tool-Specific Cleaners** (e.g., *cargo-cache*, built-in `npm cache clean`, `go clean -cache`): These are great but only target their own caches. A developer has to memorize and run 10 different commands to clean their workstation.
3. **Disk Usage Analyzers** (e.g., *ncdu*, *du*): These identify large folders but require the developer to manually browse the filesystem and delete things, which is slow and prone to human error (e.g., accidentally deleting source code).

## The Vision for `dustoff`
`dustoff` was inspired by the need for a **single, unified, developer-native tool** that:
* Targets **only** developer packages, toolchains, and build caches.
* Runs **extremely fast** (written in Rust, powered by parallel scanning).
* Provides a **sleek, minimalist interactive terminal user interface (TUI)** to let developers selectively clean caches.
* Is **safe by default**, implementing dry-runs and version-control exclusion rules.
