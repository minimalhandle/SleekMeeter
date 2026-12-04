fn main() {
    println!("cargo:rerun-if-env-changed=SLEEKMEETER_BUILD_ID");
    let id = std::env::var("SLEEKMEETER_BUILD_ID").unwrap_or_else(|_| {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        format!("{:x}", now.as_nanos())
    });
    println!("cargo:rustc-env=SLEEKMEETER_BUILD_ID={id}");
    tauri_build::build()
}
