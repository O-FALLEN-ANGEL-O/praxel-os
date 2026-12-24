// "Text and controls" in Settings: how much larger everything is drawn on this screen.
let z = 1; const tallest = {};
/** As much as you chose (1 is normal), as far as there is room: the pages are laid out for 320 pixels and more on a phone, and for 820 by 501 on a computer. */
export function scale(chosen) {
  // The keyboard of a phone makes the page lower, not the text smaller.
  const w = innerWidth, h = matchMedia('(pointer:coarse)').matches ? (tallest[w] = Math.max(tallest[w] || 0, innerHeight)) : innerHeight;
  z = Math.min(chosen, Math.max(1, w < 560 ? w / 320 : h <= 500 ? 1 : Math.min(w / (w < 820 ? 400 : 820), h / 501)));
  return z = Math.floor(z * 1000) / 1000;
}
/** Which of these sizes the screen has no more than, for style rules that would otherwise go by the size of the screen without the enlargement: "w1180 h640". */
export const small = () => [['w', 349], ['w', 359], ['w', 1099], ['w', 1180], ['w', 1699], ['h', 640]].filter(([k, n]) => (k === 'w' ? innerWidth : innerHeight) / z <= n).map((x) => x.join('')).join(' ');
/** One pixel of a style sheet is this many pixels of the screen. The pointer reports pixels of the screen. */
export const zoom = () => z;
/** Where something stands, in the pixels of a style sheet. */
export function spot(e) {
  const d = document.documentElement, k = d.getBoundingClientRect().width / d.offsetWidth || 1, r = e.getBoundingClientRect(); // older browsers already answer in these
  return { left: r.left / k, right: r.right / k, top: r.top / k, bottom: r.bottom / k };
}
