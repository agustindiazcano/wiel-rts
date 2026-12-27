//! Builds the C17 kernels of `csrc/`, only with the feature `c-kernels` (on by default). The hot file is built once
//! per instruction set and the best one is chosen when the game starts.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "c-kernels")]
    kernels();
}

#[cfg(feature = "c-kernels")]
fn kernels() {
    println!("cargo:rerun-if-changed=csrc");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets it"));
    let x86 = std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|a| a == "x86_64");
    let build = |name: &str, file: &str, define: Option<&str>, gnu: &[&str], msvc: &[&str]| {
        let mut c = cc::Build::new();
        // Each one in its own folder: the same file gives several objects.
        let dir = out.join(name);
        std::fs::create_dir_all(&dir).expect("folder for the kernels");
        c.file(file).std("c17").warnings(true).out_dir(dir);
        // Fast in debug builds too, or the labs could not be tried there.
        c.opt_level(3).debug(false);
        if !x86 {
            c.define("WK_ONLY_SCALAR", None);
        }
        if let Some(d) = define {
            c.define(d, None);
        }
        let msvc_like = c.get_compiler().is_like_msvc();
        for flag in if msvc_like { msvc } else { gnu } {
            c.flag(flag);
        }
        if !msvc_like {
            // `a * b + c` is only fused where the code says so: equal runs in every build.
            c.flag("-ffp-contract=off").flag("-fno-math-errno").flag("-fno-trapping-math");
        }
        c.cargo_metadata(false).compile(name);
    };
    let physics = "csrc/phys/phys_kernel.c";
    // At the same time: each variant takes a compiler several seconds.
    std::thread::scope(|s| {
        s.spawn(|| build("wiel_phys_scalar", physics, None, &[], &[]));
        if x86 {
            s.spawn(|| build("wiel_phys_sse2", physics, Some("WK_SSE2"), &["-msse2"], &[]));
            s.spawn(|| build("wiel_phys_avx2", physics, Some("WK_AVX2"), &["-mavx2", "-mfma"], &["/arch:AVX2"]));
        }
        build("wiel_kernels", "csrc/wiel_kernels.c", None, &[], &[]);
    });
    // In this order: the one that calls goes first, since some linkers only look forward.
    for name in ["wiel_kernels", "wiel_phys_scalar", "wiel_phys_sse2", "wiel_phys_avx2"] {
        if x86 || name == "wiel_kernels" || name == "wiel_phys_scalar" {
            println!("cargo:rustc-link-search=native={}", out.join(name).display());
            println!("cargo:rustc-link-lib=static={name}");
        }
    }
}
