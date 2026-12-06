use std::{env, fs, path::PathBuf};

fn compress_asset(src: &PathBuf, dst: &PathBuf) {
    let raw = fs::read(src).unwrap_or_else(|e| {
        panic!("missing staged installer asset {}: {e}", src.display());
    });
    let compressed = miniz_oxide::deflate::compress_to_vec(&raw, 9);
    fs::write(dst, compressed).unwrap_or_else(|e| {
        panic!("failed writing compressed asset {}: {e}", dst.display());
    });
}

fn main() {
    println!("cargo:rerun-if-changed=setup.rc");
    println!("cargo:rerun-if-changed=../aether.ico");
    println!("cargo:rerun-if-env-changed=AETHER_SFX_STAGE_DIR");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("setup.rc", embed_resource::NONE)
            .manifest_required()
            .expect("could not embed the Aether SFX icon");
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let stage_dir = env::var_os("AETHER_SFX_STAGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("..").join("stage").join("sfx"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    let ui_src = stage_dir.join("aether-setup-ui.exe");
    let loader_src = stage_dir.join("WebView2Loader.dll");
    let inner_src = stage_dir.join("aether-inner-setup.exe");

    println!("cargo:rerun-if-changed={}", ui_src.display());
    println!("cargo:rerun-if-changed={}", loader_src.display());
    println!("cargo:rerun-if-changed={}", inner_src.display());

    compress_asset(&ui_src, &out_dir.join("setup_ui.deflate"));
    compress_asset(&loader_src, &out_dir.join("wv2loader.deflate"));
    fs::copy(&inner_src, out_dir.join("inner_setup.exe")).unwrap_or_else(|e| {
        panic!(
            "missing staged inner setup {}: {e}",
            inner_src.display()
        );
    });
}
