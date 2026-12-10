import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';
import 'package:native_toolchain_rust/native_toolchain_rust.dart';

const _cratePath = '../../../crates/tornadocash/ffi';
const _workspacePath = '../../../crates';

// Android 15+ devices can use 16 KB pages; Play requires native libraries
// aligned for them. native_toolchain_rust adds this flag itself from 1.1.0.
const _androidPageSizeRustflags = '-C link-arg=-Wl,-z,max-page-size=16384';
const _androidTargets = ['aarch64-linux-android', 'x86_64-linux-android'];

Future<void> main(List<String> args) async {
  await build(args, (input, output) async {
    if (!input.config.buildCodeAssets) return;
    final code = input.config.code;

    await RustBuilder(
      assetName: 'uniffi:kohaku_tornadocash_ffi',
      cratePath: _cratePath,
      extraCargoBuildArgs: const ['--locked'],
      extraCargoEnvironmentVariables: {
        // The hooks runner does not forward the shell's value, so cargo would
        // otherwise link for its own default iOS version.
        if (code.targetOS == OS.iOS)
          'IPHONEOS_DEPLOYMENT_TARGET': '${code.iOS.targetVersion}.0',
        if (code.targetOS == OS.android)
          for (final target in _androidTargets)
            'CARGO_TARGET_${target.replaceAll('-', '_').toUpperCase()}_RUSTFLAGS':
                _androidPageSizeRustflags,
      },
    ).run(input: input, output: output);

    // native_toolchain_rust 1.0.4 only tracks source files, so a manifest,
    // lockfile or toolchain change would otherwise reuse a stale library.
    output.dependencies.addAll([
      input.packageRoot.resolve('$_cratePath/Cargo.toml'),
      input.packageRoot.resolve('$_cratePath/rust-toolchain.toml'),
      input.packageRoot.resolve('$_workspacePath/Cargo.toml'),
      input.packageRoot.resolve('$_workspacePath/Cargo.lock'),
    ]);
  });
}
