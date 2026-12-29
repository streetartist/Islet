#[path = "support/islet_build.rs"]
mod islet_build;
fn main() {
    println!("cargo:rerun-if-changed=support");
    islet_build::vertex();
    islet_build::material("lagoon", "examples/gallery/lagoon.hlsl");
    islet_build::material("silk", "examples/studio/silk.hlsl");
}
