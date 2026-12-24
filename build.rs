// The interface, the app catalog and the add-ons are embedded: rebuild when they change.
fn main() {
    for d in ["ui", "catalog", "plugins"] {
        println!("cargo:rerun-if-changed={d}");
    }
}
