//! Generates the Dart bindings for `kohaku-tornadocash-ffi` from its compiled
//! library.
//!
//! Usage: `kohaku-tornadocash-ffi-bindgen <library> <out-dir>`, run inside the
//! cargo workspace.

use std::env;

use anyhow::bail;
use camino::Utf8Path;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [library, out_dir] = args.as_slice() else {
        bail!("usage: kohaku-tornadocash-ffi-bindgen <library> <out-dir>");
    };

    let crate_dir = Utf8Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let config = crate_dir.join("uniffi.toml");

    uniffi_dart::r#gen::generate_dart_bindings(
        &crate_dir.join("src/lib.rs"),
        Some(&config),
        Some(Utf8Path::new(out_dir)),
        Utf8Path::new(library),
        true,
    )
}
