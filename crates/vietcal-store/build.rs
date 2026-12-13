fn main() {
    println!("cargo:rerun-if-changed=src/providers/eventkit.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("src/providers/eventkit.m")
            .flags(["-fobjc-arc", "-fblocks"])
            .compile("vietcal_eventkit");
        println!("cargo:rustc-link-lib=framework=EventKit");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=objc");
    }
}
