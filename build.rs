extern crate clap;

use clap::Shell;
use std::env;
use std::path::PathBuf;
use std::process::Command;

include!("src/cli.rs");

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/cli.rs");
    println!("cargo:rerun-if-changed=src/macos.m");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        let target = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "aarch64" => "arm64-apple-macos11.0",
            "x86_64" => "x86_64-apple-macos10.15",
            arch => panic!("Unsupported macOS architecture: {}", arch),
        };
        let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("macos.o");
        let status = Command::new("clang")
            .args(&["-target", target, "-fobjc-arc", "-c", "src/macos.m", "-o"])
            .arg(&object)
            .status()
            .expect("Install Xcode Command Line Tools to build the macOS picker");
        assert!(status.success(), "Failed to compile the macOS picker");
        println!("cargo:rustc-link-arg={}", object.display());
        // Rust links with -nodefaultlibs. Clang's @available checks need
        // the compiler runtime when targeting older macOS releases.
        let resources = Command::new("clang")
            .arg("-print-resource-dir")
            .output()
            .expect("Could not locate the Clang runtime");
        assert!(
            resources.status.success(),
            "Could not locate the Clang runtime"
        );
        let runtime = PathBuf::from(String::from_utf8(resources.stdout).unwrap().trim())
            .join("lib/darwin/libclang_rt.osx.a");
        println!("cargo:rustc-link-arg={}", runtime.display());
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=ServiceManagement");
        println!("cargo:rustc-link-lib=framework=Carbon");
        println!("cargo:rustc-link-lib=objc");
    }

    let mut app = get_cli();
    for shell in [Shell::Bash, Shell::Fish, Shell::Zsh].iter() {
        app.gen_completions("xcolor", *shell, env::var("OUT_DIR").unwrap());
    }
}
