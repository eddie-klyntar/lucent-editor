fn main() {
    println!("cargo:rerun-if-changed=lucent.rc");
    println!("cargo:rerun-if-changed=assets/lucent.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("lucent.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to embed the LUCENT Windows icon resource");
    }
}
