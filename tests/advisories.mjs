// Known security problems of the packages inside PraxelOS, asked from osv.dev. It sends their public names and versions, nothing else.
//   node tests/advisories.mjs
// Two reports are expected, for rsa and crypto-bigint: both are about secret keys, and PraxelOS only checks signatures with public ones.
import { readFileSync } from 'node:fs';
const EXPECTED = new Set(['RUSTSEC-2023-0071', 'GHSA-c38w-74pg-36hr', 'RUSTSEC-2026-0387']);
// Only packages with a "source" come from outside. Our own have none.
const list = [...readFileSync(new URL('../Cargo.lock', import.meta.url), 'utf8').matchAll(/\[\[package\]\]\r?\nname = "([^"]+)"\r?\nversion = "([^"]+)"\r?\nsource/g)].map(([, name, version]) => ({ version, package: { name, ecosystem: 'crates.io' } }));
const ask = async (path, body) => { const r = await fetch(`https://api.osv.dev/v1/${path}`, body && { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }); if (!r.ok) throw new Error(`osv.dev answered ${r.status}`); return r.json(); };
const { results } = await ask('querybatch', { queries: list }); let fresh = 0;
for (const [i, r] of results.entries()) for (const { id } of r.vulns || []) {
  const known = EXPECTED.has(id); fresh += !known; console.log(`${known ? 'known' : 'NEW  '} ${list[i].package.name} ${list[i].version}  ${id}  ${(await ask(`vulns/${id}`)).summary}`);
}
console.log(`${list.length} packages, ${fresh} new`); process.exitCode = fresh ? 1 : 0;
