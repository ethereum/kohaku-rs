# kohaku-stealth-wasm

WASM bindings for the `kohaku-stealth` ERC-8441 scheme 3 client, modeled on the existing WASM crates.

Exports: `scheme3KeysFromSeed`, `scheme3KeysFromMaster`, `scheme3MetaAddressFromMaster`, `scheme3ParseMetaAddress`, `scheme3Send`, `scheme3SendWithRandomness` (test vectors only), `scheme3Scan`, `scheme3RecoverSpendingKey`, `scheme3RecoverSpendingKeyFromSeed`, `scheme3SchemeId`.

Byte inputs and outputs are `Uint8Array`s.
