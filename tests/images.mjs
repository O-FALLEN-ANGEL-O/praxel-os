// Asks the registries whether every app in the store can still be downloaded, for Arm and for x86 servers.
//   node tests/images.mjs
// It reads lists only and downloads no image. An app that says "arch" in its app.json is only asked for that one.
import { readdirSync, readFileSync } from 'node:fs';
const store = new URL('../catalog/', import.meta.url), json = async (url, o) => { const r = await fetch(url, { signal: AbortSignal.timeout(20000), ...o }); return { r, j: await r.json().catch(() => ({})) }; };

/** Docker Hub answers this page without counting it as a download. */
async function hub(name, tag) {
  const { r, j } = await json(`https://hub.docker.com/v2/repositories/${name.includes('/') ? name : `library/${name}`}/tags/${tag}`);
  if (!r.ok) throw new Error(`Docker Hub answers ${r.status}`);
  return j.images.filter((i) => i.os === 'linux').map((i) => [i.architecture, i.size]);
}
async function other(host, name, tag) {
  const url = `https://${host}/v2/${name}/manifests/${tag}`, accept = ['application/vnd.oci.image.index.v1+json', 'application/vnd.docker.distribution.manifest.list.v2+json'].join();
  let { r, j } = await json(url, { headers: { accept } });
  if (r.status === 401) {
    const ask = Object.fromEntries([...(r.headers.get('www-authenticate') || '').matchAll(/(\w+)="([^"]*)"/g)].map((m) => [m[1], m[2]]));
    const { j: t } = await json(`${ask.realm}?${new URLSearchParams({ service: ask.service || host, scope: ask.scope || `repository:${name}:pull` })}`);
    ({ r, j } = await json(url, { headers: { accept, authorization: `Bearer ${t.token || t.access_token}` } }));
  }
  if (!r.ok) throw new Error(`${host} answers ${r.status}`);
  return (j.manifests || []).filter((m) => m.platform?.os === 'linux').map((m) => [m.platform.architecture, 0]);
}
let bad = 0;
const apps = readdirSync(store).map((id) => ({ id, text: readFileSync(new URL(`${id}/compose.yaml`, store), 'utf8'), app: JSON.parse(readFileSync(new URL(`${id}/app.json`, store), 'utf8')) }));
const lines = await Promise.all(apps.map(async ({ id, text, app }) => {
  const want = (app.arch || ['aarch64', 'x86_64']).map((a) => ({ aarch64: 'arm64', x86_64: 'amd64' })[a]), out = [];
  for (const image of new Set([...text.matchAll(/^\s*image:\s*"?([^\s"]+)/gm)].map((m) => m[1]))) {
    if (image.endsWith(':local')) { out.push(`${image} is built on the server`); continue; }
    const [, host, name, tag = 'latest'] = /^(?:([^/]*[.:][^/]*)\/)?([^:]+)(?::(.+))?$/.exec(image);
    try {
      const has = await (host ? other(host, name, tag) : hub(name, tag)), miss = want.filter((a) => !has.some(([b]) => a === b)), size = has.find(([a]) => a === 'arm64')?.[1];
      if (miss.length) bad++; out.push(`${image} ${miss.length ? `MISSING for ${miss.join(' and ')}` : `ok${size ? `, ${Math.round(size / 1048576)} MB on Arm` : ''}`}`);
    } catch (e) { bad++; out.push(`${image} FAILED: ${e.message}`); }
  }
  return `${id}: ${out.join('; ')}`;
}));
console.log(lines.join('\n')); console.log(`\n${apps.length} apps, ${bad} images with a problem`); process.exitCode = bad ? 1 : 0;
