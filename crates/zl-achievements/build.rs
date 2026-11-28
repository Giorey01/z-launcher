//! Builds the hashing part of rcheevos (MIT, `third_party/rcheevos`) into the crate. Only the
//! console hashers are compiled: no runtime, no client, no network code of rcheevos.

fn main() {
    let root = std::path::Path::new("../../third_party/rcheevos");
    let files = [
        "src/rhash/hash.c",
        "src/rhash/cdreader.c",
        "src/rhash/md5.c",
        "src/rhash/aes.c",
        "src/rc_compat.c",
    ];
    let mut build = cc::Build::new();
    build
        .include(root.join("include"))
        .include(root.join("src"))
        .warnings(false)
        .opt_level(2);
    for file in files {
        build.file(root.join(file));
        println!("cargo:rerun-if-changed={}", root.join(file).display());
    }
    build.compile("rcheevos_hash");
    println!("cargo:rerun-if-changed=build.rs");
}
