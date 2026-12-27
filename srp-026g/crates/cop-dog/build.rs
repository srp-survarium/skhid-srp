use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(cop_dog_env_data)");
    println!("cargo:rerun-if-env-changed=SRP_COP_DOG_DATA");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out_dir.join("dog_clips_data.rs");

    if let Ok(src) = env::var("SRP_COP_DOG_DATA") {
        let path = PathBuf::from(&src);
        println!("cargo:rerun-if-changed={src}");
        println!("cargo:rustc-cfg=cop_dog_env_data");
        let bytes = fs::read(&path).unwrap_or_else(|e| {
            panic!("SRP_COP_DOG_DATA={src} could not be read: {e}");
        });
        fs::write(&dest, bytes).expect("write dog_clips_data.rs");
    }
}
