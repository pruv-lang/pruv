fn main() {
    napi_build::setup();
    println!("cargo:rerun-if-env-changed=PRUV_GENERATED");
}
