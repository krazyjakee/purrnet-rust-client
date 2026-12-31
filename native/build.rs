use std::{env, fs, path::PathBuf};

fn directory(name: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={name}");
    let path =
        env::var_os(name).unwrap_or_else(|| panic!("set {name} as shown in sample/README.md"));
    fs::canonicalize(&path).unwrap_or_else(|e| panic!("cannot open {name}={path:?}: {e}"))
}

fn main() {
    let source = directory("CHEETAH_SRC");
    let build = directory("CHEETAH_BUILD");
    let game = build.join("sample");
    for path in [
        game.join("game.h"),
        game.join("game.c"),
        game.join("game_identity.c"),
        build.join("platform/libpurr_platform.a"),
        build.join("engine/libpurr.a"),
    ] {
        println!("cargo:rerun-if-changed={}", path.display());
        assert!(
            path.is_file(),
            "missing {}. Run sample/build.sh first",
            path.display()
        );
    }
    let generated = fs::read_to_string(game.join("game.c")).unwrap();
    assert!(
        generated.contains("const purr_embed_game purr_game_embed ="),
        "missing embed support. Rebuild the game with purrc --embed"
    );
    let mut cc = cc::Build::new();
    for dir in [
        source.join("engine/include"),
        source.join("platform/include"),
        game.clone(),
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
        .file(game.join("game.c"))
        .file(game.join("game_identity.c"))
        .compile("walk");
    for (dir, lib) in [("platform", "purr_platform"), ("engine", "purr")] {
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
