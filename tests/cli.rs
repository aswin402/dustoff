use std::fs::{self, File};
use std::process::Command;

fn dustoff() -> Command {
    Command::new(env!("CARGO_BIN_EXE_dustoff"))
}

#[test]
fn scan_path_reports_project_cache() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("node_app");
    let node_modules = project.join("node_modules");
    fs::create_dir_all(&node_modules).unwrap();
    File::create(project.join("package.json")).unwrap();
    fs::write(node_modules.join("dep.js"), "module.exports = 1;").unwrap();

    let output = dustoff()
        .args(["scan", "--path"])
        .arg(&project)
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Node.js"), "stdout was: {stdout}");
    assert!(stdout.contains("node_modules"), "stdout was: {stdout}");
}

#[test]
fn scan_path_reports_frontend_and_build_output_caches() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("web_app");
    let next = project.join(".next");
    let dist = project.join("dist");
    fs::create_dir_all(&next).unwrap();
    fs::create_dir_all(&dist).unwrap();
    File::create(project.join("package.json")).unwrap();
    fs::write(next.join("build.bin"), "next").unwrap();
    fs::write(dist.join("bundle.js"), "bundle").unwrap();

    let output = dustoff()
        .args(["scan", "--path"])
        .arg(&project)
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(".next"), "stdout was: {stdout}");
    assert!(stdout.contains("dist"), "stdout was: {stdout}");
}

#[test]
fn clean_path_dry_run_keeps_project_cache() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("rust_app");
    let target = project.join("target");
    fs::create_dir_all(&target).unwrap();
    File::create(project.join("Cargo.toml")).unwrap();
    fs::write(target.join("artifact"), "compiled").unwrap();

    let output = dustoff()
        .args(["clean", "--path"])
        .arg(&project)
        .args(["--dry-run", "--yes"])
        .output()
        .unwrap();

    assert!(output.status.success());
    assert!(target.exists(), "dry-run removed target directory");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Would delete"), "stdout was: {stdout}");
}

#[test]
fn scan_path_warns_on_invalid_local_config() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("configured_app");
    let dist = project.join("dist");
    fs::create_dir_all(&dist).unwrap();
    fs::write(project.join(".dustoff.toml"), "clean_directories = [").unwrap();
    fs::write(dist.join("bundle.js"), "bundle").unwrap();

    let output = dustoff()
        .args(["scan", "--path"])
        .arg(&project)
        .output()
        .unwrap();

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("failed to parse local config"),
        "stderr was: {stderr}"
    );
}

#[test]
fn global_scan_smoke_with_isolated_home() {
    let temp = tempfile::tempdir().unwrap();

    let output = dustoff()
        .env_clear()
        .env("HOME", temp.path())
        .arg("scan")
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Scanning global developer caches"),
        "stdout was: {stdout}"
    );
    assert!(
        stdout.contains("Reclaimable Space Breakdown"),
        "stdout was: {stdout}"
    );
}

#[test]
fn clean_path_yes_removes_project_cache_and_history_reports_it() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let project = temp.path().join("rust_app_clean");
    let target = project.join("target");
    fs::create_dir_all(&target).unwrap();
    File::create(project.join("Cargo.toml")).unwrap();
    fs::write(target.join("artifact"), "compiled").unwrap();

    let clean_output = dustoff()
        .env_clear()
        .env("HOME", &home)
        .args(["clean", "--path"])
        .arg(&project)
        .args(["--yes"])
        .output()
        .unwrap();

    assert!(clean_output.status.success());
    assert!(!target.exists(), "clean did not remove target directory");

    let history_output = dustoff()
        .env_clear()
        .env("HOME", &home)
        .arg("history")
        .output()
        .unwrap();

    assert!(history_output.status.success());
    let stdout = String::from_utf8_lossy(&history_output.stdout);
    assert!(stdout.contains("Clean Local"), "stdout was: {stdout}");
    assert!(stdout.contains("target"), "stdout was: {stdout}");
}

#[test]
fn schedule_add_list_remove_uses_fake_crontab_file() {
    let temp = tempfile::tempdir().unwrap();
    let crontab = temp.path().join("crontab.txt");

    let add_output = dustoff()
        .env("DUSTOFF_CRONTAB_FILE", &crontab)
        .args([
            "schedule",
            "add",
            "--name",
            "nightly_clean",
            "--cron",
            "0 2 * * *",
            "--args",
            "clean --yes --older-than 7d",
        ])
        .output()
        .unwrap();

    assert!(add_output.status.success());
    let crontab_contents = fs::read_to_string(&crontab).unwrap();
    assert!(crontab_contents.contains("DUSTOFF START: nightly_clean"));
    assert!(crontab_contents.contains("clean --yes --older-than 7d"));

    let list_output = dustoff()
        .env("DUSTOFF_CRONTAB_FILE", &crontab)
        .args(["schedule", "list"])
        .output()
        .unwrap();

    assert!(list_output.status.success());
    let stdout = String::from_utf8_lossy(&list_output.stdout);
    assert!(stdout.contains("nightly_clean"), "stdout was: {stdout}");
    assert!(
        stdout.contains("clean --yes --older-than 7d"),
        "stdout was: {stdout}"
    );

    let remove_output = dustoff()
        .env("DUSTOFF_CRONTAB_FILE", &crontab)
        .args(["schedule", "remove", "--name", "nightly_clean"])
        .output()
        .unwrap();

    assert!(remove_output.status.success());
    let crontab_contents = fs::read_to_string(&crontab).unwrap_or_default();
    assert!(!crontab_contents.contains("nightly_clean"));
}

#[test]
fn global_scan_warns_on_invalid_global_config() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let config_dir = home.join(".config/dustoff");
    fs::create_dir_all(&config_dir).unwrap();
    fs::write(
        config_dir.join("config.toml"),
        r#"
            [[global_caches]]
            name = "docker"
            label = "Docker Override"
            description = "Should not shadow built-in docker cache"
            paths = ["~/docker"]
        "#,
    )
    .unwrap();

    let output = dustoff()
        .env_clear()
        .env("HOME", &home)
        .arg("scan")
        .output()
        .unwrap();

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("reserved global cache name"),
        "stderr was: {stderr}"
    );
}

#[test]
fn clean_path_warns_on_ignored_global_filters() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("node_app");
    let node_modules = project.join("node_modules");
    fs::create_dir_all(&node_modules).unwrap();
    File::create(project.join("package.json")).unwrap();
    fs::write(node_modules.join("dep.js"), "module.exports = 1;").unwrap();

    let output = dustoff()
        .args(["clean", "--path"])
        .arg(&project)
        .args(["--cargo", "--docker", "--yes"])
        .output()
        .unwrap();

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--cargo"), "stdout was: {stdout}");
    assert!(stdout.contains("--docker"), "stdout was: {stdout}");
    assert!(
        !stdout.contains("Cleaning global"),
        "global cache clean must not run for --path mode: {stdout}"
    );
}
