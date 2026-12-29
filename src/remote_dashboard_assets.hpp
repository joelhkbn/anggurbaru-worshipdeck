#pragma once
#include <string_view>

namespace abw::remote {
inline constexpr std::string_view dashboard_html = R"ABW(
<!doctype html>
<html lang="id">
<head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Remote Worship Deck</title><link rel="stylesheet" href="/remote.css"></head>
<body><main id="deck"><header class="masthead"><p class="eyebrow">ANGGUR BARU</p><h1>Remote Worship Deck</h1>
<p id="status" aria-live="polite">Pindai QR dari laptop.</p></header>
<section id="live-card" class="card" aria-labelledby="live-heading">
<h2 id="live-heading">Live</h2><p id="position" aria-live="polite">Belum Live</p>
<div id="live-nav" class="nav" hidden><button id="previous" type="button" disabled>Sebelumnya</button>
<button id="forward" type="button" disabled>Berikutnya</button></div>
<p id="live-hint" class="hint" hidden>Tombol ini hanya berpindah slide dalam item Live.</p></section>
<section id="preview-off" class="card" aria-labelledby="preview-off-heading" hidden>
<h2 id="preview-off-heading">Siapkan Preview</h2>
<p class="hint">Aktifkan pilihan lagu dan latar di laptop.</p></section>
<section id="preview-panel" class="card" aria-labelledby="preview-heading" hidden>
<div class="heading"><h2 id="preview-heading">Siapkan Preview</h2>
<button id="catalog-refresh" type="button" class="secondary">Muat ulang</button></div>
<p class="hint">Lagu dan latar masuk ke Preview saja. Go Live tetap dari laptop.</p>
<div class="choices" role="group" aria-label="Jenis bahan">
<button id="pick-songs" type="button" class="secondary" aria-pressed="true">Lagu</button>
<button id="pick-backgrounds" type="button" class="secondary" aria-pressed="false">Latar</button>
</div>
<label for="catalog-search">Cari bahan</label>
<input id="catalog-search" type="search" maxlength="96" placeholder="Ketik judul" autocomplete="off">
<label for="catalog-select">Pilih bahan</label>
<select id="catalog-select" disabled><option value="">Pilih lagu...</option></select>
<button id="catalog-prepare" class="prepare" type="button" disabled>Ke Preview</button>
<p id="catalog-feedback" class="hint feedback" role="status"></p></section>
</main><script src="/remote.js" defer></script></body></html>
)ABW";

inline constexpr std::string_view dashboard_css = R"ABW(
:root{color-scheme:light;font:1rem/1.5 system-ui,sans-serif;background:#f5f1f8;color:#20162b;
--s1:4px;--s2:8px;--s3:12px;--s4:16px;--s5:24px;--s6:32px;
--accent:#4b2a67;--ink-soft:#544c60;--line:#e2d8ea}
*{box-sizing:border-box}[hidden]{display:none!important}
main{max-width:560px;margin:auto;padding:var(--s4);display:grid;gap:var(--s4)}
.masthead{padding:var(--s2) var(--s1) 0}
.eyebrow{margin:0 0 var(--s1);color:#674783;font-size:.75rem;font-weight:750;letter-spacing:.08em}
h1,h2,p{margin-top:0}h1{margin:0 0 var(--s1);font-size:1.75rem;line-height:1.2}
#status{margin:0;color:var(--ink-soft)}
h2{margin:0;font-size:1.125rem;line-height:1.25}
.heading{display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:var(--s2)}
.card{padding:var(--s4);border:1px solid var(--line);border-radius:var(--s3);background:white;min-width:0}
#position{font-size:1.75rem;font-weight:750;margin:var(--s1) 0 var(--s2);line-height:1.25}
.nav,.choices{display:flex;flex-wrap:wrap;gap:var(--s2)}
.nav>button,.choices>button{flex:1 1 7rem;min-inline-size:0;overflow-wrap:anywhere}
button,input,select{min-height:48px;max-width:100%;padding:var(--s2) var(--s3);border:1px solid #70528a;
border-radius:var(--s2);font:inherit}
button{background:var(--accent);color:white;font-weight:650}
button:disabled,input:disabled,select:disabled{background:#eee9f0;color:#554e5d;border-color:#cec5d4}
button:focus-visible,input:focus-visible,select:focus-visible{outline:3px solid #1e527b;outline-offset:2px}
.secondary{background:#f6f2fa;color:var(--accent)}
.secondary[aria-pressed=true]{background:#e7d7f0;color:#331648;border-color:#5e3276;box-shadow:inset 0 -3px currentColor}
.hint{margin:var(--s2) 0 0;color:var(--ink-soft);font-size:.9rem}
.choices{margin:var(--s4) 0}.prepare,input,select{width:100%}
label{display:block;margin:var(--s3) 0 var(--s1);font-size:.9rem;font-weight:650}
.prepare{margin-top:var(--s3)}.feedback:not(:empty){min-height:var(--s5)}
@media(max-width:360px){
body{margin:0}.masthead h1{font-size:1.5rem}
.heading h2{font-size:1rem}
.heading button{font-size:.875rem;padding-inline:var(--s2);white-space:normal}
}
@media(min-width:720px){
main.operator-layout{max-width:896px;grid-template-columns:minmax(256px,3fr) minmax(0,5fr);
align-items:start;gap:var(--s5);padding:var(--s6) var(--s5)}
.masthead{grid-column:1/-1}.card{padding:var(--s5)}
}
)ABW";

inline constexpr std::string_view dashboard_js = R"ABW(
(() => {
  "use strict";
  const get = id => document.getElementById(id);
  const status = get("status"), position = get("position");
  const previous = get("previous"), forward = get("forward");
  const deck = get("deck"), nav = get("live-nav"), liveHint = get("live-hint"), previewOff = get("preview-off");
  const panel = get("preview-panel"), reload = get("catalog-refresh");
  const songs = get("pick-songs"), backgrounds = get("pick-backgrounds");
  const search = get("catalog-search"), select = get("catalog-select");
  const prepare = get("catalog-prepare"), feedback = get("catalog-feedback");
  const token = location.hash.slice(1);
  if (location.hash) history.replaceState(null, "", location.pathname);
  if (!token || !/^[a-f0-9]{32}$/.test(token)) return;

  const authorization = "Bearer " + token;
  let current = null, refreshing = false, sending = false, ended = false;
  let catalog = [], visible = [], kind = "song", catalogPhase = "idle", catalogEpoch = 0;
  let catalogPosting = false, workingNote = "", confirmation = null;

  function request(path, method, headers, signal) {
    const options = {method, credentials:"omit", cache:"no-store", redirect:"error",
      headers:Object.assign({Authorization:authorization}, headers || {})};
    if (method === "POST") options.body = "";
    if (signal) options.signal = signal;
    return fetch(path, options);
  }
  function label(el, content) {
    if (el.textContent !== content) el.textContent = content;
  }
  function option(value, title) {
    const el = document.createElement("option");
    el.value = value;
    el.textContent = title;
    return el;
  }

  function prepareAllowed() {
    return !ended && current && current.previewEnabled === true;
  }
  function clearCatalog() {
    if (panel.hidden && catalogPhase === "idle" && !catalogPosting) return;
    ++catalogEpoch;
    if (confirmation) confirmation.abort();
    confirmation = null;
    catalog = [];
    visible = [];
    kind = "song";
    catalogPhase = "idle";
    catalogPosting = false;
    workingNote = "";
    panel.hidden = true;
    search.value = "";
    select.replaceChildren(option("", "Pilih lagu..."));
    select.disabled = prepare.disabled = true;
    label(feedback, "");
  }
  function catalogControls() {
    const blocked = catalogPhase !== "ready" || catalogPosting || sending;
    reload.disabled = catalogPosting || catalogPhase === "loading";
    songs.disabled = backgrounds.disabled = catalogPosting;
    search.disabled = blocked;
    select.disabled = blocked || !visible.length;
    prepare.disabled = blocked || !visible.some(item => item.id === select.value);
  }
  function catalogMessage() {
    const noun = kind === "song" ? "lagu" : "latar";
    if (workingNote) return workingNote;
    if (catalogPhase === "loading") return "Memuat pustaka dari laptop...";
    if (catalogPhase === "error") return "Pustaka tidak tersedia. Coba Muat ulang.";
    if (catalogPhase === "ready" && !visible.length)
      return search.value.trim() ? "Tidak ada " + noun + " yang cocok." :
        "Belum ada " + noun + " di pustaka yang tersedia.";
    return "";
  }
  function renderCatalog(keepSelection) {
    const prior = keepSelection ? select.value : "";
    const term = search.value.trim().toLocaleLowerCase("id");
    visible = catalog.filter(item => item.kind === kind &&
      (!term || item.title.toLocaleLowerCase("id").includes(term)));
    songs.setAttribute("aria-pressed", String(kind === "song"));
    backgrounds.setAttribute("aria-pressed", String(kind === "background"));
    select.replaceChildren(option("", kind === "song" ? "Pilih lagu..." : "Pilih latar..."),
      ...visible.map(item => option(item.id, item.title)));
    select.value = visible.some(item => item.id === prior) ? prior : "";
    catalogControls();
    label(feedback, catalogMessage());
  }
  function parseCatalog(s) {
    if (!s || !Array.isArray(s.items) || s.items.length > 128) return null;
    const ids = new Set(), encoder = new TextEncoder();
    for (const item of s.items) {
      if (!item || typeof item.id !== "string" || !/^[0-9]{1,20}-[0-9]{1,20}\/[0-9]{1,4}$/.test(item.id) ||
          ids.has(item.id) || (item.kind !== "song" && item.kind !== "background") ||
          typeof item.title !== "string" || !item.title.trim() || encoder.encode(item.title).length > 160)
        return null;
      ids.add(item.id);
    }
    return s.items.map(item => ({id:item.id, title:item.title, kind:item.kind}));
  }

  function endSession() {
    ended = true;
    update(null, "Sesi berakhir. Pindai QR baru.");
  }
  function update(s, note) {
    current = s;
    previous.disabled = !s || sending || !s.controlsEnabled || !s.previous;
    forward.disabled = !s || sending || !s.controlsEnabled || !s.forward;
    const live = s && s.hasLive ? "Slide " + s.slideNumber + " / " + s.slideCount : "Belum Live";
    const masked = s && s.hasLive ? {black:" · Black",clear:" · Clear",logo:" · Logo"}[s.mask] || "" : "";
    label(position, live + masked);
    const operator = !!(s && (s.remoteOperator === true || s.previewEnabled === true || s.controlsEnabled));
    label(status, note || (operator ? "Remote tersambung" : "Monitor saja"));
    nav.hidden = liveHint.hidden = !operator;
    previewOff.hidden = !s || s.remoteOperator !== true || s.previewEnabled === true;
    deck.classList.toggle("operator-layout", !previewOff.hidden || !!prepareAllowed());
    if (!prepareAllowed()) {
      clearCatalog();
    } else if (panel.hidden) {
      panel.hidden = false;
      loadCatalog();
    } else {
      catalogControls();
    }
  }
  function valid(s) {
    return s && typeof s.revision === "string" && /^[0-9]{1,20}$/.test(s.revision) &&
      (s.previewEnabled === undefined || typeof s.previewEnabled === "boolean") &&
      (s.remoteOperator === undefined || typeof s.remoteOperator === "boolean") &&
      ["hasLive","controlsEnabled","previous","forward"].every(k => typeof s[k] === "boolean") &&
      Number.isSafeInteger(s.slideNumber) && Number.isSafeInteger(s.slideCount) &&
      s.slideNumber >= 0 && s.slideCount >= s.slideNumber &&
      ["normal","black","clear","logo"].includes(s.mask) && (!s.controlsEnabled || s.mask === "normal") &&
      (s.hasLive ? s.slideNumber > 0 : s.slideNumber === 0 && s.slideCount === 0) &&
      (s.controlsEnabled || (!s.previous && !s.forward));
  }
  async function refresh() {
    if (refreshing || sending || ended) return;
    refreshing = true;
    if (!current) label(status, "Memeriksa status");
    try {
      const r = await request("/api/state", "GET");
      if (ended) return;
      if (r.status === 401 || r.status === 403 || r.status === 503) return endSession();
      if (!r.ok) return update(null, "Status tidak tersedia");
      const s = await r.json();
      if (!ended && !sending) update(valid(s) ? s : null, valid(s) ? "" : "Status tidak valid");
    } catch (_) {
      if (!ended && !sending) update(null, "Koneksi terputus");
    } finally {
      refreshing = false;
    }
  }
  async function loadCatalog(note) {
    if (!prepareAllowed() || catalogPosting || catalogPhase === "loading") return;
    const epoch = ++catalogEpoch;
    workingNote = note || "";
    catalog = [];
    catalogPhase = "loading";
    renderCatalog(false);
    try {
      const r = await request("/api/catalog", "GET");
      if (epoch !== catalogEpoch || !prepareAllowed()) return;
      if (r.status === 401 || r.status === 503) return endSession();
      if (r.status === 403) return clearCatalog();
      const list = r.ok ? parseCatalog(await r.json()) : null;
      if (epoch !== catalogEpoch || !prepareAllowed()) return;
      catalog = list || [];
      catalogPhase = list ? "ready" : "error";
      if (!list) workingNote = "";
    } catch (_) {
      if (epoch !== catalogEpoch || !prepareAllowed()) return;
      workingNote = "";
      catalogPhase = "error";
    }
    renderCatalog(false);
  }
  async function waitForPreview(r, epoch, item) {
    workingNote = "Masuk antrean. Menunggu konfirmasi laptop...";
    label(feedback, workingNote);
    const controller = new AbortController();
    confirmation = controller;
    const deadline = setTimeout(() => controller.abort(), 5500);
    const unknown = "Hasil belum terkonfirmasi. Cek Preview di laptop.";
    try {
      const reply = await r.json();
      if (!reply || typeof reply.requestId !== "string" || !/^[0-9]{1,20}$/.test(reply.requestId))
        return unknown;
      for (let i = 0; i < 16; ++i) {
        if (i) await new Promise(resolve => setTimeout(resolve, 300));
        if (epoch !== catalogEpoch || !prepareAllowed()) return "";
        if (controller.signal.aborted) break;
        const check = await request("/api/preview-status/" + reply.requestId, "GET", null, controller.signal);
        if (epoch !== catalogEpoch || !prepareAllowed()) return "";
        if (check.status === 401 || check.status === 503) { endSession(); return ""; }
        if (check.status === 403) { clearCatalog(); return ""; }
        if (!check.ok) return unknown;
        const result = await check.json();
        if (epoch !== catalogEpoch || !prepareAllowed()) return "";
        if (result && result.status === "applied")
          return item.kind === "song" ? "Lagu sudah masuk Preview di laptop." : "Latar sudah diterapkan ke Preview.";
        if (result && result.status === "rejected")
          return item.kind === "song" ? "Lagu belum masuk Preview. Coba pilih lagi." :
            "Latar belum diterapkan. Cek apakah sudah ada bahan di Preview.";
        if (!result || result.status !== "pending") return unknown;
      }
      return "Belum ada konfirmasi dari laptop. Cek Preview sebelum mencoba lagi.";
    } catch (_) {
      return unknown;
    } finally {
      clearTimeout(deadline);
      if (confirmation === controller) confirmation = null;
    }
  }
  async function prepareItem() {
    if (!prepareAllowed() || catalogPosting || catalogPhase !== "ready" || sending) return;
    const item = visible.find(entry => entry.id === select.value);
    if (!item) return;
    const epoch = catalogEpoch;
    catalogPosting = true;
    workingNote = "Mengirim ke laptop...";
    catalogControls();
    label(feedback, workingNote);
    try {
      const r = await request("/api/preview/" + item.id, "POST");
      if (epoch !== catalogEpoch || !prepareAllowed()) return;
      if (r.status === 401 || r.status === 503) return endSession();
      if (r.status === 403) return clearCatalog();
      if (r.status === 409) {
        catalogPosting = false;
        return loadCatalog("Pilihan tadi berubah. Pilih ulang setelah pustaka dimuat.");
      }
      const outcome = r.status === 202 ? await waitForPreview(r, epoch, item) : "Permintaan gagal. Coba lagi.";
      if (epoch !== catalogEpoch || !prepareAllowed()) return;
      workingNote = outcome;
      select.value = "";
    } catch (_) {
      if (epoch !== catalogEpoch || !prepareAllowed()) return;
      workingNote = "Koneksi terputus. Cek Preview sebelum mencoba lagi.";
    } finally {
      if (epoch === catalogEpoch && prepareAllowed()) {
        catalogPosting = false;
        catalogControls();
        label(feedback, catalogMessage());
      }
    }
  }
  async function navigate(forwardDirection) {
    if (sending || ended || !current || !current.controlsEnabled ||
        !(forwardDirection ? current.forward : current.previous)) return;
    const revision = current.revision;
    sending = true;
    update(current, "Mengirim permintaan");
    try {
      const r = await request(forwardDirection ? "/api/forward" : "/api/previous", "POST",
        {"X-Worship-Revision":revision});
      if (ended) return;
      if (r.status === 401 || r.status === 503) return endSession();
      label(status, r.status === 202 ? "Permintaan diterima" : "Pilih ulang dari status terbaru");
    } catch (_) {
      if (!ended) update(null, "Koneksi terputus");
    } finally {
      sending = false;
      if (!ended) setTimeout(refresh, 150);
    }
  }
  function pick(next) {
    if (!prepareAllowed() || catalogPosting || kind === next) return;
    kind = next;
    search.value = "";
    workingNote = "";
    renderCatalog(false);
  }
  songs.addEventListener("click", () => pick("song"));
  backgrounds.addEventListener("click", () => pick("background"));
  reload.addEventListener("click", () => loadCatalog());
  search.addEventListener("input", () => {
    workingNote = "";
    renderCatalog(true);
  });
  select.addEventListener("change", () => {
    workingNote = "";
    catalogControls();
    label(feedback, catalogMessage());
  });
  prepare.addEventListener("click", prepareItem);
  previous.addEventListener("click", () => navigate(false));
  forward.addEventListener("click", () => navigate(true));
  window.addEventListener("pagehide", () => {
    ended = true;
    clearCatalog();
  });
  async function tick() {
    await refresh();
    if (!ended) setTimeout(tick, 800);
  }
  tick();
})();
)ABW";
}
