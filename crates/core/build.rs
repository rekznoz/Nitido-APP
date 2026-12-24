// Build servers set CI; tests about a real desktop are skipped there.
fn main() {
    println!("cargo::rustc-check-cfg=cfg(ci)");
    println!("cargo::rerun-if-env-changed=CI");
    if std::env::var_os("CI").is_some() {
        println!("cargo::rustc-cfg=ci");
    }
}
