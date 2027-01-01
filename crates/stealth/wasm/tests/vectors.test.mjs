
// Checks the kohaku-stealth WASM bindings against the shared erc8441-ts vectors
// (scheme3-known-answers.json and scheme3-v1.json, copied unchanged into kohaku PR #461).
import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';

const require = createRequire(import.meta.url);
const wasm = require(process.argv[2] ?? '../../wasm-node/kohaku_stealth_wasm.js');

const dir = new URL('./vectors/', import.meta.url);
const known = JSON.parse(readFileSync(new URL('scheme3-known-answers.json', dir), 'utf8')).vectors;
const pack = JSON.parse(readFileSync(new URL('scheme3-v1.json', dir), 'utf8'));

const hex = (h) => Uint8Array.from(Buffer.from(h.replace(/^0x/, ''), 'hex'));
const toHex = (b) => '0x' + Buffer.from(b).toString('hex');
const addr = (h) => hex(h);

let passed = 0;
let failed = 0;
const failures = [];
function check(name, fn) {
    try {
        fn();
        passed++;
    } catch (e) {
        failed++;
        failures.push(name + ': ' + (e && e.message ? e.message : e));
    }
}
function eq(a, b, what) {
    if (String(a).toLowerCase() !== String(b).toLowerCase()) {
        throw new Error(what + ' mismatch: got ' + String(a).slice(0, 80) + ' want ' + String(b).slice(0, 80));
    }
}
function throws(fn, what) {
    let threw = false;
    try { fn(); } catch { threw = true; }
    if (!threw) throw new Error(what + ' did not throw');
}

console.log('schemeId from wasm:', wasm.scheme3SchemeId());
console.log('meta-address length in vectors:', hex(known[0].metaAddress).length);

check('keys from seed match all 12 known-answer meta-addresses, spending and tracking keys', () => {
    eq(known.length, 12, 'vector count');
    for (const ka of known) {
        const keys = wasm.scheme3KeysFromSeed(hex(ka.seed));
        eq(toHex(keys.metaAddress), ka.metaAddress, ka.id + ' meta');
        eq(toHex(keys.spendingKey), ka.spendingKey, ka.id + ' spending');
        eq(toHex(keys.trackingKey), ka.trackingKey, ka.id + ' tracking');
    }
});

check('send with vector randomness reproduces all 12 known-answer payments', () => {
    for (const ka of known) {
        const rnd = new Uint8Array([...hex(ka.esk), ...hex(ka.m)]);
        const p = wasm.scheme3SendWithRandomness(hex(ka.metaAddress), rnd);
        eq(p.schemeId, 3, 'schemeId');
        eq(p.stealthAddress, ka.stealthAddress, ka.id + ' stealth address');
        eq(toHex(p.ephemeralPubKey), ka.ephemeralPubKey, ka.id + ' ephemeral');
        eq(p.viewTag, ka.viewTag, ka.id + ' view tag');
    }
});

check('scan finds all 12 known-answer payments and rejects the other recipients', () => {
    const recipients = { ...pack.recipients, ...pack.extra.recipients };
    for (const ka of known) {
        const m = wasm.scheme3Scan(hex(ka.trackingKey), hex(ka.metaAddress), addr(ka.stealthAddress), hex(ka.ephemeralPubKey), Uint8Array.of(ka.viewTag));
        if (!m) throw new Error(ka.id + ' not found');
        eq(m.stealthAddress, ka.stealthAddress, ka.id + ' match');
        for (const [name, r] of Object.entries(recipients)) {
            if (name === ka.recipient) continue;
            const other = wasm.scheme3Scan(hex(r.trackingKey), hex(r.metaAddress), addr(ka.stealthAddress), hex(ka.ephemeralPubKey), Uint8Array.of(ka.viewTag));
            if (other) throw new Error(ka.id + ' matched foreign recipient ' + name);
        }
    }
});

check('spending-key recovery matches all 12 known answers, from keys and from seed', () => {
    for (const ka of known) {
        const k1 = wasm.scheme3RecoverSpendingKey(hex(ka.spendingKey), hex(ka.trackingKey), hex(ka.metaAddress), addr(ka.stealthAddress), hex(ka.ephemeralPubKey), Uint8Array.of(ka.viewTag));
        eq(toHex(k1), ka.stealthKey, ka.id + ' key');
        const k2 = wasm.scheme3RecoverSpendingKeyFromSeed(hex(ka.seed), addr(ka.stealthAddress), hex(ka.ephemeralPubKey), Uint8Array.of(ka.viewTag));
        eq(toHex(k2), ka.stealthKey, ka.id + ' key from seed');
    }
});

check('random send round trips through scan and recovery, and differs each time', () => {
    const r = pack.recipients.A;
    const keys = wasm.scheme3KeysFromSeed(hex(r.seed));
    const a = wasm.scheme3Send(keys.metaAddress);
    const b = wasm.scheme3Send(keys.metaAddress);
    if (a.stealthAddress === b.stealthAddress) throw new Error('two sends gave the same address');
    const m = wasm.scheme3Scan(keys.trackingKey, keys.metaAddress, addr(a.stealthAddress), a.ephemeralPubKey, a.metadata);
    if (!m) throw new Error('fresh payment not found');
    const k = wasm.scheme3RecoverSpendingKey(keys.spendingKey, keys.trackingKey, keys.metaAddress, addr(a.stealthAddress), a.ephemeralPubKey, a.metadata);
    eq(k.length, 32, 'key length');
});

check('master derivation at index 0 equals the kohaku-stealth Account path and is stable', () => {
    const master = new Uint8Array(32).fill(0xa5);
    const a = wasm.scheme3KeysFromMaster(master, 0);
    const b = wasm.scheme3MetaAddressFromMaster(master, 0);
    eq(toHex(a.metaAddress), toHex(b), 'master meta');
    const c = wasm.scheme3KeysFromMaster(master, 1);
    if (toHex(c.metaAddress) === toHex(a.metaAddress)) throw new Error('index 1 equals index 0');
    console.log('  master [a5;32] index 0 meta length:', a.metaAddress.length);
});

check('malformed input is rejected', () => {
    throws(() => wasm.scheme3KeysFromSeed(new Uint8Array(10)), 'short seed');
    throws(() => wasm.scheme3Send(new Uint8Array(66)), 'scheme 1 meta');
    throws(() => wasm.scheme3ParseMetaAddress(hex(pack.recipients.A.metaAddress).slice(0, 100)), 'truncated meta');
    throws(() => wasm.scheme3Scan(new Uint8Array(10), hex(pack.recipients.A.metaAddress), new Uint8Array(20), new Uint8Array(10), Uint8Array.of(1)), 'short tracking');
    const ka = known[0];
    const foreign = pack.recipients.B;
    throws(() => wasm.scheme3RecoverSpendingKey(hex(foreign.spendingKey), hex(foreign.trackingKey), hex(foreign.metaAddress), addr(ka.stealthAddress), hex(ka.ephemeralPubKey), Uint8Array.of(ka.viewTag)), 'foreign recovery');
});

for (const f of failures) console.log('FAIL', f);
console.log('wasm vector checks: ' + passed + ' passed, ' + failed + ' failed');
process.exit(failed ? 1 : 0);
