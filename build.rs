fn main() {
    let _ = dotenvy::from_filename(".env.local");
    let _ = dotenvy::from_filename(".env");
    let _ = dotenvy::dotenv();

    println!("cargo:rerun-if-changed=.env.local");
    println!("cargo:rerun-if-changed=.env");

    let gateway = std::env::var("DELULU_GATEWAY_URL").unwrap_or_default();
    println!("cargo:rustc-env=DELULU_GATEWAY_URL={}", gateway.trim_end_matches('/'));

    let hmac_sec = std::env::var("DELULU_HMAC_SECRET")
        .unwrap_or_default();
    println!("cargo:rustc-env=DELULU_HMAC_SECRET={}", hmac_sec);

    let search_key = std::env::var("DELULU_SEARCH_KEY").unwrap_or_default();
    println!("cargo:rustc-env=DELULU_SEARCH_KEY={}", search_key.trim());

    #[cfg(target_os = "windows")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let mpv_dir = std::path::Path::new(&manifest_dir).join("mpv-x64");
        let src_dll = mpv_dir.join("libmpv-2.dll");

        if !src_dll.exists() {
            let _ = std::fs::create_dir_all(&mpv_dir);
            let url = std::env::var("DELULU_MPV_ZIP_URL").unwrap_or_else(|_| {
                "https://github.com/delulu-org/delulu_shell_lib/releases/download/v1.0.1/mpv-x64.zip".to_string()
            });
            let zip_path = mpv_dir.join("mpv-x64.zip");
            let ps_cmd = format!(
                "Invoke-WebRequest -Uri '{}' -OutFile '{}' -UseBasicParsing; Expand-Archive -Path '{}' -DestinationPath '{}' -Force; Remove-Item '{}' -Force",
                url,
                zip_path.display(),
                zip_path.display(),
                mpv_dir.display(),
                zip_path.display()
            );
            let status = std::process::Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
                .status()
                .expect("failed to invoke powershell to download libmpv");
            if !status.success() {
                panic!("failed to download libmpv from {url}");
            }
        }

        if mpv_dir.exists() {
            println!("cargo:rustc-link-search=native={}", mpv_dir.display());
            println!("cargo:rustc-link-lib=dylib=mpv");
            println!("cargo:rustc-link-arg=/LIBPATH:{}", mpv_dir.display());

            if let Ok(out_dir_str) = std::env::var("OUT_DIR") {
                let out_dir = std::path::PathBuf::from(out_dir_str);
                if let Some(target_dir) = out_dir.ancestors().nth(3) {
                    if !src_dll.exists() {
                        panic!(
                            "missing {}: the app cannot start without libmpv",
                            src_dll.display()
                        );
                    }
                    let dst_dll = target_dir.join("libmpv-2.dll");
                    let _ = std::fs::copy(&src_dll, &dst_dll);
                }
            }
        }
    }
}
