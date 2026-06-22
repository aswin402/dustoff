# Implementation Plan: CLI Cron Scheduling 📅

## Phase 1: Create `src/schedule.rs` & Unit Tests (TDD)
- **Goal**: Implement purely functional crontab parser and editor logic with comprehensive unit tests before integrating system I/O.
- **Tasks**:
  1. Add `mod schedule;` to `src/main.rs`.
  2. Create `src/schedule.rs` containing:
     * `ScheduledJob` struct: `name: String`, `cron: String`, `args: String`.
     * `parse_crontab_string(content: &str) -> Vec<ScheduledJob>`
     * `update_crontab_string(content: &str, job: &ScheduledJob) -> String`
     * `remove_from_crontab_string(content: &str, name: &str) -> String`
  3. Write unit tests:
     * `test_parse_crontab`: validates identification of dustoff schedules.
     * `test_add_new_job`: checks appending dustoff job block to existing user crontab.
     * `test_update_existing_job`: checks overwriting an existing dustoff job block while keeping its position.
     * `test_remove_job`: checks complete erasure of a dustoff job block without affecting other crontab lines.

---

## Phase 2: Implement CLI Integration and Crontab Subprocess I/O
- **Goal**: Bridge the parsed crontab logic with Linux processes.
- **Tasks**:
  1. Implement command execution helpers in `src/schedule.rs`:
     * `read_crontab() -> Result<String>`: Executes `crontab -l`, returns output, or defaults to `""` if user has no crontab.
     * `write_crontab(content: &str) -> Result<()>`: Pipes string to `crontab -` stdin.
  2. Implement subcommand routing functions:
     * `run_schedule_add(name: &str, cron: &str, args: &str) -> Result<()>`
     * `run_schedule_list() -> Result<()>`
     * `run_schedule_remove(name: &str) -> Result<()>`

---

## Phase 3: Wire into CLI Subcommands in `src/main.rs`
- **Goal**: Expose the subcommand under `dustoff schedule`.
- **Tasks**:
  1. Update `Commands` enum in `src/main.rs`:
     ```rust
     Schedule {
         #[command(subcommand)]
         command: ScheduleCommands,
     }
     ```
  2. Create `ScheduleCommands` enum:
     * `Add { #[arg(short, long)] name: String, #[arg(short, long)] cron: String, #[arg(short, long)] args: String }`
     * `List`
     * `Remove { #[arg(short, long)] name: String }`
  3. Update `main()` to route to the schedule action functions.

---

## Phase 4: Verification & Docs Sync
- **Goal**: Confirm integration is functional and keep documentation up to date.
- **Tasks**:
  1. Run `cargo test` to verify all TDD rules pass.
  2. Test interactive scheduling locally:
     * Add a mock task: `dustoff schedule add --name test --cron "*/5 * * * *" --args "clean -y"`
     * View list: `dustoff schedule list`
     * Remove task: `dustoff schedule remove --name test`
  3. Update `CHANGELOG.md`, `README.md`, and features documentation.
