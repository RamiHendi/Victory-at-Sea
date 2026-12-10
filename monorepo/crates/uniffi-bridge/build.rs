fn main() {
    // Using UniFFI 0.28 proc-macro scaffolding (`uniffi::setup_scaffolding!()` in src/lib.rs).
    // No external .udl file generation step is required.
    println!("cargo:rerun-if-changed=src/lib.rs");
}
