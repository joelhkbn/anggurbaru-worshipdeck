"use strict";
const $ = id => document.getElementById(id);
const key = "abw-hotspot-session";
let token = location.hash.slice(1);
let state = null, busy = false, generation = 0;
try {
  if (/^[a-f0-9]{32}$/.test(token)) {
    sessionStorage.setItem(key, token);
    history.replaceState(null, "", location.pathname);
  } else token = sessionStorage.getItem(key) || "";
} catch {}
const valid = /^[a-f0-9]{32}$/.test(token);
const controls = $("controls"), previous = $("previous"), forward = $("forward");
function status(message, alert = false) {
  $("status").textContent = message;
  $("status").toggleAttribute("data-alert", alert);
}
function render() {
  const s = state;
  controls.hidden = !s?.operator;
  previous.disabled = busy || !s?.previous;
  forward.disabled = busy || !s?.forward;
  $("role").textContent = !s ? "Remote lokal" : s.operator ? "Remote operator" : "Monitor panggung";
  $("position").textContent = s?.count ? "SLIDE " + s.index + " / " + s.count : "SEDANG TAYANG";
  $("title").textContent = s?.title || "Belum ada slide";
  $("current").textContent = s?.current || "—";
  $("next").textContent = s?.next || "—";
  if (s) {
    const mode = {black:" · Black",logo:" · Logo",clear_text:" · Clear"}[s.mode] || "";
    status((s.title ? "Live" : "Siap") + mode + (s.operator && !s.enabled ? " · kontrol dikunci di laptop" : ""));
  }
}
async function request(path, options = {}) {
  const abort = new AbortController();
  const timer = setTimeout(() => abort.abort(), 1800);
  try {
    return await fetch(path, {
      ...options, cache:"no-store", signal:abort.signal,
      headers:{"Authorization":"Bearer " + token, ...options.headers},
    });
  } finally { clearTimeout(timer); }
}
async function update() {
  const id = ++generation;
  try {
    const response = await request("/api/state");
    const data = response.ok ? await response.json() : null;
    if (generation !== id) return;
    state = data;
    render();
    if (!data) status(response.status === 401 ? "Sesi berakhir. Pindai QR baru dari laptop." : "Remote tidak tersedia.", true);
  } catch {
    if (generation !== id) return;
    state = null;
    render();
    status("Koneksi putus. Cek hotspot dan server di laptop.", true);
  }
}
async function go(direction) {
  if (busy || !state?.[direction]) return;
  busy = true;
  const revision = state.revision;
  ++generation;
  render();
  try {
    await request("/api/" + direction, {method:"POST",headers:{"X-Worship-Revision":String(revision)}});
  } catch {} // Never retry a command; only read back current state.
  finally { await update(); busy = false; if (state) render(); }
}
previous.addEventListener("click", () => go("previous"));
forward.addEventListener("click", () => go("forward"));
async function poll() {
  if (!document.hidden && !busy) await update();
  setTimeout(poll, 450);
}
if (valid) poll(); else status("Pindai QR Monitor atau Remote dari laptop untuk memulai.", true);
document.addEventListener("visibilitychange", () => { if (!document.hidden && valid && !busy) update(); });
