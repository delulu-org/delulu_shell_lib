fn main() {
    let _ = dotenvy::from_filename(".env.local");
    let _ = dotenvy::from_filename(".env");
    let _ = dotenvy::dotenv();

    println!("cargo:rerun-if-changed=.env.local");
    println!("cargo:rerun-if-changed=.env");

    let gateway = std::env::var("DELULU_GATEWAY_URL")
        .or_else(|_| std::env::var("CF_EDGE_GATEWAY"))
        .unwrap_or_else(|_| "https://delulu-cdn.org-delulu.workers.dev".to_string());
    println!("cargo:rustc-env=DELULU_GATEWAY_URL={}", gateway.trim_end_matches('/'));

    let hmac_sec = std::env::var("DELULU_HMAC_SECRET")
        .unwrap_or_default();
    println!("cargo:rustc-env=DELULU_HMAC_SECRET={}", hmac_sec);
}
