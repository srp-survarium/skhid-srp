use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(cop_dog_env_data)");
    println!("cargo:rerun-if-env-changed=SRP_COP_DOG_DATA");

    if let Ok(src) = env::var("SRP_COP_DOG_DATA") {
        let path = PathBuf::from(&src);
        assert!(
            path.is_file(),
            "SRP_COP_DOG_DATA={src} does not exist or is not a file"
        );
        println!("cargo:rerun-if-changed={src}");
        println!("cargo:rustc-cfg=cop_dog_env_data");
    }
}
