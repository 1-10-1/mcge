use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=SLANG_LIB_DIR");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }

    let Some(directory) = env::var_os("SLANG_LIB_DIR") else {
        return;
    };

    let library = PathBuf::from(directory).join("libslang.so");

    let Ok(target) = fs::canonicalize(library) else {
        return;
    };

    if target.file_name().is_some_and(|name| {
        name.to_string_lossy().starts_with("libslang-compiler.so")
    }) {
        println!("cargo:rustc-link-lib=dylib=slang-compiler");
    }
}
