#[cfg(windows)]
include!("../tools/papier.rs");

#[cfg(not(windows))]
fn main() {
    eprintln!("Der Papierlauf benötigt Windows.");
}
