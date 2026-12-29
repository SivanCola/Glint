use std::{env, path::PathBuf, process::Command};
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut objects = vec![];
    for name in [
        "counters.c",
        "events.m",
        "sources.m",
        "desktop.m",
        "material.m",
    ] {
        let file = format!("native/{name}");
        println!("cargo:rerun-if-changed={file}");
        let obj = out.join(format!("{name}.o"));
        let mut cc = Command::new("xcrun");
        cc.args([
            "clang",
            "-arch",
            match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
                "aarch64" => "arm64",
                "x86_64" => "x86_64",
                _ => panic!("Unsupported architecture"),
            },
            "-Wall",
            "-Wextra",
            "-O2",
            "-mmacosx-version-min=14.0",
        ]);
        if env::var_os("CARGO_FEATURE_DESKTOP_TEST").is_some() {
            cc.arg("-DMONITOR_DESKTOP_TEST");
            println!("cargo:rerun-if-changed=../../tools/m3/input.m");
            println!("cargo:rerun-if-changed=../../tools/m4b/probe.m");
        }
        if name.ends_with(".m") {
            cc.args(["-fobjc-arc", "-fblocks"]);
        }
        assert!(
            cc.args(["-c", &file, "-o"])
                .arg(&obj)
                .status()
                .unwrap()
                .success()
        );
        objects.push(obj);
    }
    assert!(
        Command::new("xcrun")
            .args(["ar", "rcs"])
            .arg(out.join("libglint_native.a"))
            .args(objects)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=glint_native");
    for framework in [
        "AppKit",
        "Carbon",
        "SystemConfiguration",
        "ServiceManagement",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    println!("cargo:rustc-link-lib=objc");
}
