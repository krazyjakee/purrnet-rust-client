use std::{env, fs, path::PathBuf};

fn directory(name: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={name}");
    let path =
        env::var_os(name).unwrap_or_else(|| panic!("set {name} as shown in sample/README.md"));
    let path =
        fs::canonicalize(&path).unwrap_or_else(|e| panic!("cannot open {name}={path:?}: {e}"));
    // Cargo interprets each stdout line as a potential build directive.
    assert!(
        path.to_str().is_some_and(|s| !s.contains(['\r', '\n'])),
        "{name} must be a single-line UTF-8 path"
    );
    path
}

fn main() {
    let source = directory("CHEETAH_SRC");
    let build = directory("CHEETAH_BUILD");
    let game = build.join("sample");
    let libraries = [("platform", "purr_platform"), ("engine", "purr")];
    let required = |path: PathBuf| {
        println!("cargo:rerun-if-changed={}", path.display());
        assert!(
            path.is_file(),
            "missing {}. Run sample/build.sh first",
            path.display()
        );
        path
    };
    required(game.join("game.h"));
    let simulation = required(game.join("game.c"));
    let identity = required(game.join("game_identity.c"));
    for (dir, lib) in libraries {
        required(build.join(dir).join(format!("lib{lib}.a")));
    }
    let generated = fs::read_to_string(&simulation).unwrap();
    assert!(
        generated.contains("const purr_embed_game purr_game_embed ="),
        "missing embed support. Rebuild the game with purrc --embed"
    );
    let mut cc = cc::Build::new();
    for dir in [
        source.join("engine/include"),
        source.join("platform/include"),
    ] {
        println!("cargo:rerun-if-changed={}", dir.display());
        cc.include(dir);
    }
    for file in ["bridge.c", "position.c", "action.c"] {
        println!("cargo:rerun-if-changed={file}");
        cc.file(file);
    }
    cc.compiler("clang")
        .std("c17")
        .define("PURR_HAS_EMBED", "1")
        .flag("-fno-fast-math")
        .flag("-ffp-contract=off")
        .flag("-fno-optimize-sibling-calls")
        .include(game)
        .file(simulation)
        .file(identity)
        .compile("walk");
    for (dir, lib) in libraries {
        println!(
            "cargo:rustc-link-search=native={}",
            build.join(dir).display()
        );
        println!("cargo:rustc-link-lib=static={lib}");
    }
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
        println!("cargo:rustc-link-lib=framework=Security");
    }
}
