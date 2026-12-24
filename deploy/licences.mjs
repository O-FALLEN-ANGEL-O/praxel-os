// Writes ui/licences.txt and desktop-widgets/licences.txt: every piece of other people's work inside
// PraxelOS and inside the widgets for Windows, with its licence.
//   node deploy/licences.mjs      run it after changing a Cargo.toml or adding a font or library
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..'), rule = '-'.repeat(78);
/** The Rust packages of a program. Only what ends up in it, not what is needed to build or test it. */
function packages(manifest, platform) {
  const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--filter-platform', platform, '--manifest-path', join(root, manifest)], { maxBuffer: 1e9 }));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n])), info = new Map(meta.packages.map((p) => [p.id, p])), used = new Set();
  (function take(id) { if (used.has(id)) return; used.add(id); for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) take(d.pkg); })(meta.resolve.root);
  return [...used].map((id) => info.get(id)).filter((p) => p.source).sort((a, b) => a.name.localeCompare(b.name));
}
const tidy = (t) => t.replace(/\r/g, '').replace(/[ \t]+$/gm, '').trim(), files = (p, re) => { const d = dirname(p.manifest_path); return readdirSync(d).filter((f) => re.test(f)).map((f) => tidy(readFileSync(join(d, f), 'utf8'))); };
const mit = (who) => `MIT License\n\nCopyright (c) ${who}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
/** Writes the list of one program. `more` holds what is no Rust package: what it is, and its text. */
function list(to, title, crates, more) {
const apache = ['the Rust standard library'], own = new Map(), notices = [];
for (const p of crates) {
  const name = `${p.name} ${p.version}`, l = p.license || ''; notices.push(...files(p, /^notice/i).map((t) => [name, t]));
  if (/Apache-2\.0/.test(l)) { apache.push(name); if (!/ AND /.test(l)) continue; }
  const texts = files(p, /^(licen[sc]e|copying|unlicense)/i).filter((t) => !/Apache License\s+Version 2\.0/.test(t)); if (!texts.length && /MIT/.test(l)) texts.push(mit(p.authors.join(', ') || p.name)); if (!texts.length) throw new Error(`No licence text for ${name} (${l})`);
  for (const t of texts) own.set(t, [...(own.get(t) || []), name]);
}
for (const [what, text] of more) own.set(text, [what]);
const out = [title, ...[...own].sort((a, b) => a[1][0].localeCompare(b[1][0])).map(([t, n]) => `${rule}\n${n.join(', ')}\n${rule}\n\n${t}`), ...notices.map(([n, t]) => `${rule}\nNotice from ${n}\n${rule}\n\n${t}`), `${rule}\nUnder the Apache License 2.0:\n${apache.join(', ')}\n${rule}\n\n${tidy(readFileSync(join(root, 'LICENSE'), 'utf8'))}`];
writeFileSync(join(root, to), `${out.join('\n\n')}\n`);
console.log(`${to}: ${crates.length} Rust packages, ${apache.length} under Apache 2.0, ${own.size} other texts, ${notices.length} notices`);
}
const ui = (f) => tidy(readFileSync(join(root, 'ui', f), 'utf8')), kept = (f) => tidy(readFileSync(join(root, 'deploy/licences', f), 'utf8'));
// The typefaces of the other looks. Three of them share the licence that is printed under Barlow.
const whose = (f) => /^Copyright \d+ The \w+ Project Authors \([^)]+\)/.exec(ui(`fonts/${f}.LICENSE`))[0];
list('ui/licences.txt', `WHAT PRAXELOS IS MADE FROM\n\nPraxelOS is under the Apache License 2.0. It was inspired by ServerUI, Copyright 2026 Skyrekon Private Limited, Apache License 2.0, and shares no code with it.\nThe drawings, icons and wallpapers were made for PraxelOS. The marks of the apps in the store come from Simple Icons (CC0 1.0); they belong to their owners and only say which app is which.\n\nIt contains the work below. Thank you to everyone who wrote it.`, packages('Cargo.toml', 'aarch64-unknown-linux-musl'), [
  ['Barlow and Barlow Condensed typefaces', ui('fonts/Barlow.LICENSE')],
  ['Inter, Noto Sans and Roboto typefaces', `${['Inter', 'NotoSans', 'Roboto'].map(whose).join('\n')}\n\nPraxelOS carries the Latin letters of each, unchanged.\n\nThis Font Software is licensed under the SIL Open Font License, Version 1.1.\nIts text is the one printed above, under Barlow.`],
  ['JetBrains Mono typeface', ui('fonts/JetBrainsMono.LICENSE')],
  ['Lucide signs', ui('vendor/lucide.LICENSE')],
  ['musl, the C library inside the program', kept('musl.txt')],
  ['Ubuntu Sans typeface', `PraxelOS carries its Latin letters, unchanged.\n\n${ui('fonts/UbuntuSans.LICENSE')}`],
  ['xterm.js', ui('vendor/xterm.LICENSE')],
  ['xterm.js: the parts from Visual Studio Code', mit('2015 - present Microsoft Corporation')],
]);
list('desktop-widgets/licences.txt', `WHAT PRAXEL WIDGETS IS MADE FROM\n\nPraxel Widgets belongs to PraxelOS and is under the Apache License 2.0. The idea of widgets as text files comes from Rainmeter, whose code it does not share. It writes with the typefaces of your Windows and brings none.\nThe weather comes from Open-Meteo, https://open-meteo.com, under the licence CC BY 4.0.\n\nIt contains the work below. Thank you to everyone who wrote it.`, packages('desktop-widgets/Cargo.toml', 'x86_64-pc-windows-gnu'), [
  ['MinGW-w64, the C library inside the program', kept('mingw-w64.txt')],
  ['MinGW-w64: winpthreads', kept('winpthreads.txt')],
  ['libgcc, from the GNU Compiler Collection', 'Copyright (C) Free Software Foundation, Inc.\n\nUnder the GNU General Public License, version 3 or later, with the GCC Runtime Library Exception, version 3.1. The exception allows it inside programs under any licence.'],
]);
