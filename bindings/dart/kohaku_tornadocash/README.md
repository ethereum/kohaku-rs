# kohaku_tornadocash

Dart bindings for `kohaku-tornadocash-ffi`, generated with [uniffi-dart](https://github.com/Uniffi-Dart/uniffi-dart).

The package's build hook compiles the Rust crate for each target with [rustup](https://rustup.rs), using the toolchain in `crates/tornadocash/ffi/rust-toolchain.toml`.

## Generating the bindings

The generated Dart in `lib/src/` is not committed. From the repository root:

```sh
(cd crates/tornadocash/ffi && rustup toolchain install)
cd crates
cargo build -p kohaku-tornadocash-ffi
# libkohaku_tornadocash_ffi.dylib on macOS
cargo run -p kohaku-tornadocash-ffi-bindgen -- \
  target/debug/libkohaku_tornadocash_ffi.so ../bindings/dart/kohaku_tornadocash/lib/src
cd ../bindings/dart/kohaku_tornadocash
dart test
```

## Platforms

The build hook only builds for the targets listed in `crates/tornadocash/ffi/rust-toolchain.toml`. To build for another platform, add its target there.

Android builds are 64-bit only for now: build with `--target-platform android-arm64,android-x64`.

## Types

Hashes, field elements, nullifiers and secrets are `0x`-prefixed hex strings. Malformed input throws `UniffiInternalError`.

## Limitations

- `u64` values above `9223372036854775807` (`i64` max) appear negative in Dart.
- Call `dispose()` at most once, and don't use an object after disposing it. That includes keeping it in a `Set` or as a `Map` key, since `==` and `hashCode` call into Rust.
- Every string passed to or returned from Rust leaks its native buffers (fixed on uniffi-dart main by Uniffi-Dart/uniffi-dart#180 and Uniffi-Dart/uniffi-dart#182).

## Example

```dart
import 'package:kohaku_tornadocash/kohaku_tornadocash.dart';

void main() {
  final note = Note.random();
  final text = NoteString(note: note, symbol: 'eth', amount: '0.1', chainId: 1).toString();
  final parsed = NoteString.parse(text: text);
  assert(parsed.commitment() == note.commitment());
}
```
