# Design Spec: CLI Cron Scheduling (`dustoff schedule`) 📅

## 1. Goal
Provide users with the ability to schedule automated cleanup runs (e.g., weekly global cleans or nightly workspace prunes) directly from the `dustoff` command line.

## 2. Requirements & Commands
A new subcommand `schedule` will be added to the CLI:
* `dustoff schedule add --name <name> --cron <cron-expression> --args <clean-arguments>`
  Registers a new scheduled clean run.
* `dustoff schedule list`
  Displays all active schedules managed by `dustoff` in a neat terminal table.
* `dustoff schedule remove --name <name>`
  Removes a scheduled clean run by its name.

### Arguments Constraints:
* `--name` (or `-n`): A unique alphanumeric identifier for the task.
* `--cron` (or `-c`): A valid cron expression. E.g., `0 2 * * *` (every day at 2:00 AM), `0 9 * * 1` (every Monday at 9:00 AM).
* `--args` (or `-a`): The arguments passed to `dustoff` (typically starting with `clean`, e.g., `clean -y --older-than 14d` or `clean -y --path ~/projects`).

---

## 3. Technical Architecture & Linux Crontab Integration

To implement background execution on Linux without requiring a persistent daemon process running in user memory, we will leverage the native Linux `crontab` utility.

### Finding the Binary Path
To make sure cron knows where to run the binary, we will fetch the absolute path of the currently executing `dustoff` file using `std::env::current_exe()`. This is highly robust and matches local installs or global paths.

### Cron Entry Format
To identify and manage tasks, `dustoff` will embed its crontab rules between tagged comments:

```bash
# >>> DUSTOFF START: nightly_prune >>>
0 2 * * * /home/user/.local/bin/dustoff clean -y --path /home/user/projects --exclude node_modules
# <<< DUSTOFF END: nightly_prune <<<
```

This format guarantees:
1. **Safety**: We only modify or delete lines inside our own start/end block identifiers. We never touch any other custom user crontabs.
2. **Idempotency**: If the user adds a schedule with an existing name, we can cleanly replace the block instead of duplicating it.
3. **Traceability**: Users can inspect their schedules using standard `crontab -e`.

### Interacting with Crontab
We will spawn shell processes to read and write the user's crontab:
1. **Read**: Run `crontab -l`.
   * If it succeeds, capture stdout.
   * If it fails (e.g., "no crontab for user"), treat the existing crontab content as an empty string.
2. **Write**: Run `crontab -` (which reads from stdin).
   * Pipe the updated crontab string directly to the process's stdin.

---

## 4. Verification & Testing Strategy (TDD)
1. **Cron Parsing Utility**:
   * We will write a parser module to parse the raw crontab text into a list of parsed jobs.
   * We will write unit tests checking:
     * Correct parsing of custom crontabs containing multiple dustoff blocks.
     * Safe exclusion of non-dustoff cron lines.
     * Correct update/overwriting of an existing named block.
     * Correct removal of a named block.
2. **Integration Verification**:
   * Verify that `dustoff schedule list`, `add`, and `remove` execute successfully and modify the mock crontab string as expected.
