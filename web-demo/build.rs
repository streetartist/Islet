#[path = "../islet-ui/support/islet_build.rs"]
mod islet_build;

fn main() {
    islet_build::material("highlight", "../starter/examples/highlight.hlsl");
}
