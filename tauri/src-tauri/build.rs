fn main() {
    // Baked in with option_env!: without this a beta build could keep the stable channel.
    println!("cargo:rerun-if-env-changed=TALIVIO_CHANNEL");
    println!("cargo:rerun-if-changed=windows/app.manifest");
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows/app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("the Tauri build step failed");
}
