const t = document.getElementById('t'), n = document.getElementById('n'); let wait;
t.oninput = () => { clearTimeout(wait); wait = setTimeout(async () => { try { n.textContent = new TextDecoder().decode(await praxel.call(t.value)); } catch (e) { n.textContent = e.message; } }, 250); };
