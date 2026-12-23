use std::env;
use std::path::PathBuf;
use std::process::Command;

fn run(command: &mut Command) {
    let status = command.status().expect("could not start native build tool");
    assert!(status.success(), "native build tool failed: {command:?}");
}

fn main() {
    println!("cargo:rerun-if-changed=native/src/packed_bits.c");
    println!("cargo:rerun-if-changed=native/include/packed_bits.h");
    println!("cargo:rerun-if-env-changed=CC");
    println!("cargo:rerun-if-env-changed=AR");
    if env::var_os("CARGO_FEATURE_NATIVE_BITS").is_none() {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let object = out.join(if msvc { "packed_bits.obj" } else { "packed_bits.o" });
    if msvc {
        let cc = env::var_os("CC").unwrap_or_else(|| "cl".into());
        run(Command::new(cc).args(["/nologo", "/O2", "/TC", "/Inative/include", "/c", "native/src/packed_bits.c"])
            .arg(format!("/Fo{}", object.display())));
        let ar = env::var_os("AR").unwrap_or_else(|| "lib".into());
        run(Command::new(ar).arg("/nologo").arg(format!("/OUT:{}", out.join("fibu_bits.lib").display())).arg(&object));
    } else {
        let cc = env::var_os("CC").unwrap_or_else(|| "cc".into());
        run(Command::new(cc).args(["-std=c11", "-O2", "-Inative/include", "-c", "native/src/packed_bits.c", "-o"]).arg(&object));
        let ar = env::var_os("AR").unwrap_or_else(|| "ar".into());
        run(Command::new(ar).arg("crs").arg(out.join("libfibu_bits.a")).arg(&object));
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=fibu_bits");
}
