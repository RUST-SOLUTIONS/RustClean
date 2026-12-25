fn main() {
    if std::env::var("TARGET").unwrap() == "x86_64-pc-windows-gnu" {
        let dst = format!("{}/icon.o", std::env::var("OUT_DIR").unwrap());
        assert!(std::process::Command::new("x86_64-w64-mingw32-windres")
            .args([
                "--preprocessor=x86_64-w64-mingw32-gcc",
                "--preprocessor-arg=-E",
                "--preprocessor-arg=-xc",
                "-i",
                "icon.rc",
                "-o",
                &dst
            ])
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-arg={dst}");
    }
}
