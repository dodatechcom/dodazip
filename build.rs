fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=sfx_stub.rc");
        println!("cargo:rerun-if-changed=sfx_stub.manifest");
        println!("cargo:rerun-if-changed=src-tauri/icons/icon.ico");

        if let Ok(out_dir) = std::env::var("OUT_DIR") {
            let res_path = std::path::PathBuf::from(&out_dir).join("sfx_stub.res.o");
            let status = std::process::Command::new("windres")
                .args(["sfx_stub.rc", "-O", "coff", "-o"])
                .arg(&res_path)
                .status();
            if let Ok(s) = status {
                if s.success() {
                    println!("cargo:rustc-link-arg-bin=sfx_stub={}", res_path.display());
                }
            }
        }
    }
}
