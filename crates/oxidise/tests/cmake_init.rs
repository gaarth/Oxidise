#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

fn init(project: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .current_dir(project)
        .arg("init")
        .arg(project)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn init_generates_a_cmake_database_and_preserves_existing_inputs() {
    let project = oxidise::scratch_dir("cmake-init");
    fs::create_dir_all(project.join("build")).unwrap();
    fs::write(project.join("build/keep"), "existing build").unwrap();
    fs::write(
        project.join("CMakeLists.txt"),
        "cmake_minimum_required(VERSION 3.22)\nproject(probe C)\nadd_executable(probe main.c)\n",
    )
    .unwrap();
    fs::write(project.join("main.c"), "int main(void) { return 0; }\n").unwrap();

    assert!(init(&project, &["--dry-run"]).status.success());
    assert!(!project.join(".oxidise").exists());
    assert!(!project.join("oxidise.toml").exists());

    let output = init(&project, &[]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let relative_database = ".oxidise/cmake-capture/compile_commands.json";
    let manifest = fs::read_to_string(project.join("oxidise.toml")).unwrap();
    assert!(manifest.contains(&format!("compile_commands = \"{relative_database}\"")));
    let database = fs::read_to_string(project.join(relative_database)).unwrap();
    let capture = oxidise_ingest::parse_compile_commands(&database);
    assert!(capture.invalid.is_empty());
    assert_eq!(capture.commands.len(), 1);
    let command = &capture.commands[0];
    assert!(command.directory.is_dir());
    assert!(command.directory.join(&command.file).is_file());
    assert_eq!(
        fs::read_to_string(project.join("build/keep")).unwrap(),
        "existing build"
    );

    fs::copy(
        project.join(relative_database),
        project.join("compile_commands.json"),
    )
    .unwrap();
    fs::write(
        project.join("CMakeLists.txt"),
        "message(FATAL_ERROR \"broken project\")",
    )
    .unwrap();
    assert!(init(&project, &[]).status.success());
    let manifest = fs::read_to_string(project.join("oxidise.toml")).unwrap();
    assert!(manifest.contains("compile_commands = \"compile_commands.json\""));

    fs::remove_file(project.join("compile_commands.json")).unwrap();
    let output = init(&project, &[]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("CMake configure failed"));
    assert_eq!(
        fs::read_to_string(project.join("oxidise.toml")).unwrap(),
        manifest
    );
    fs::remove_dir_all(project).unwrap();
}
