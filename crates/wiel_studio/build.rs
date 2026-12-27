//! Build script compiling the optional C17 XPBD soft-tissue kernel (`csrc/soft_tissue.c`).

fn main() {
    println!("cargo:rerun-if-changed=csrc/soft_tissue.c");
    #[cfg(feature = "c-kernels")]
    {
        let mut build = cc::Build::new();
        build.file("csrc/soft_tissue.c");
        let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
        if target_env == "msvc" {
            build.flag("/O2").flag("/std:c17");
        } else {
            build.flag("-O3").flag("-std=c17");
        }
        build.compile("wiel_studio_soft");
    }
}
