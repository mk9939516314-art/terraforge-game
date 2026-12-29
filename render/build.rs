use std::{env, path::PathBuf, process::Command};

fn main() {
    let shaders = [
        ("shaders/triangle.vert", "triangle.vert.spv"),
        ("shaders/triangle.frag", "triangle.frag.spv"),
        ("shaders/chunk.vert", "chunk.vert.spv"),
        ("shaders/chunk.frag", "chunk.frag.spv"),
    ];

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR must be set"));
    for (src, dst) in shaders {
        println!("cargo:rerun-if-changed={src}");
        let out_path = out_dir.join(dst);
        let status = Command::new("glslangValidator")
            .args(["-V", src, "-o"])
            .arg(&out_path)
            .status()
            .expect("failed to invoke glslangValidator (install glslang-tools)");
        assert!(status.success(), "glslangValidator failed for {src}");
    }
}
