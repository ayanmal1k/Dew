fn main() {
    println!("cargo:rerun-if-changed=dew.ico");
    embed_resource::compile_for("dew.rc", ["dew"], embed_resource::NONE).manifest_optional().unwrap();
}
