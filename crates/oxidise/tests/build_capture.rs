#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

const PACKET: &str = "../../tests/fixtures/mixed_project";

fn reference_project(label: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let project = oxidise::scratch_dir(label);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join(PACKET);
    for name in ["packet.c", "packet.h"] {
        fs::copy(fixture.join(name), project.join(name)).unwrap();
    }
    for (name, body) in files {
        fs::write(project.join(name), body).unwrap();
    }
    project
}

fn assert_captured(project: &Path, system: &str, database: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .arg("init")
        .arg(project)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest = fs::read_to_string(project.join("oxidise.toml")).unwrap();
    assert!(
        manifest.contains(&format!("system = \"{system}\"")),
        "{manifest}"
    );
    assert!(manifest.contains(&format!("compile_commands = \"{database}\"")));
    assert!(!manifest.contains("FR-ING-002"), "{manifest}");
    let capture = oxidise_ingest::parse_compile_commands(
        &fs::read_to_string(project.join(database)).unwrap(),
    );
    assert!(capture.invalid.is_empty());
    let command = capture
        .commands
        .iter()
        .find(|command| command.file.ends_with("packet.c"))
        .expect("packet.c was not captured");
    assert!(command.directory.join(&command.file).is_file());
    if let Ok(shim) = std::env::var("OXIDISE_TEST_SHIM") {
        let output = Command::new(env!("CARGO_BIN_EXE_oxidise"))
            .current_dir(project)
            .args([
                "analyze",
                "--project",
                ".",
                "--trusted",
                "--shim",
                &shim,
                "--json",
            ])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
#[ignore = "requires Meson and Ninja"]
fn meson_reference_capture() {
    let project = reference_project(
        "meson-capture",
        &[(
            "meson.build",
            "project('packet', 'c')\nstatic_library('packet', 'packet.c')\n",
        )],
    );
    assert_captured(
        &project,
        "meson",
        ".oxidise/meson-capture/compile_commands.json",
    );
    fs::remove_dir_all(project).unwrap();
}

#[test]
#[ignore = "requires Autoconf, Automake, Make, and Bear"]
fn autotools_reference_capture() {
    let project = reference_project(
        "autotools-capture",
        &[
            (
                "configure.ac",
                "AC_INIT([packet], [1.0])\nAM_INIT_AUTOMAKE([foreign])\nAC_PROG_CC\nAM_PROG_AR\nAC_PROG_RANLIB\nAC_CONFIG_FILES([Makefile])\nAC_OUTPUT\n",
            ),
            (
                "Makefile.am",
                "noinst_LIBRARIES = libpacket.a\nlibpacket_a_SOURCES = packet.c packet.h\n",
            ),
        ],
    );
    assert_captured(
        &project,
        "autotools",
        ".oxidise/autotools-capture/compile_commands.json",
    );
    fs::remove_dir_all(project).unwrap();
}

#[test]
#[ignore = "requires Bazel"]
fn bazel_reference_capture() {
    let project = reference_project(
        "bazel-capture",
        &[
            (".bazelversion", "7.4.1\n"),
            ("MODULE.bazel", ""),
            (
                "BUILD",
                "cc_library(\n    name = \"packet\",\n    srcs = [\"packet.c\"],\n    hdrs = [\"packet.h\"],\n)\n",
            ),
        ],
    );
    assert_captured(&project, "bazel", ".oxidise/bazel-compile-commands.json");
    let _ = Command::new("bazel")
        .arg("shutdown")
        .current_dir(&project)
        .status();
    fs::remove_dir_all(project).unwrap();
}
