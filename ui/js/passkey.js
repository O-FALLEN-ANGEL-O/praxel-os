// Passkeys in the browser. The server names the site, so keys always match its address.
import { api } from './core.js';
const enc = (b) => btoa(String.fromCharCode(...new Uint8Array(b))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const dec = (s) => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), (c) => c.charCodeAt(0));
export const canPasskey = () => !!(window.PublicKeyCredential && window.isSecureContext);
const why = (e) => { if (e.name === 'InvalidStateError') throw new Error('This device already has a passkey for this server'); if (e.name === 'NotAllowedError' || e.name === 'AbortError') throw new Error('Nothing was changed: the passkey prompt was closed'); if (e.name === 'SecurityError') throw new Error('Passkeys need https, or localhost'); throw e; };
/** Removes a passkey from the device when the server does not have it, so no dead entry stays behind. */
const forget = (rpId, credentialId) => window.PublicKeyCredential.signalUnknownCredential?.({ rpId, credentialId }).catch(() => {});

export async function addPasskey(current, name) {
  const o = await api('passkeys', { body: { current } });
  const c = await navigator.credentials.create({ publicKey: {
    challenge: dec(o.challenge), rp: { id: o.site, name: 'PraxelOS' }, user: { id: new TextEncoder().encode(o.user), name: `${o.name || 'owner'}@${o.server}`, displayName: `${o.name || 'PraxelOS'} on ${o.server}` },
    pubKeyCredParams: [{ type: 'public-key', alg: -7 }, { type: 'public-key', alg: -257 }], // the two the server can check
    excludeCredentials: o.have.map((id) => ({ type: 'public-key', id: dec(id) })),
    authenticatorSelection: { residentKey: 'required', requireResidentKey: true, userVerification: 'required' },
  } }).catch(why);
  const key = c.response.getPublicKey?.();
  try {
    if (!key) throw new Error('This device uses a kind of key PraxelOS does not know');
    await api('passkeys', { method: 'PUT', body: { id: c.id, name, client: enc(c.response.clientDataJSON), data: enc(c.response.getAuthenticatorData()), key: enc(key) } });
  } catch (e) { forget(o.site, c.id); throw e; }
}
export async function usePasskey() {
  const o = await api('auth/passkey', { method: 'POST' });
  const c = await navigator.credentials.get({ publicKey: { challenge: dec(o.challenge), rpId: o.site, allowCredentials: [], userVerification: 'required' } }).catch(why);
  try {
    await api('auth/passkey/login', { body: { id: c.id, client: enc(c.response.clientDataJSON), data: enc(c.response.authenticatorData), signature: enc(c.response.signature) } });
  } catch (e) { if (e.status === 404 && o.site !== 'localhost') forget(o.site, c.id); throw e; } // localhost can be any of your servers, so it may belong to another one
}
