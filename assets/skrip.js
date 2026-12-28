// Penjalan skrip pengguna untuk ekstensi seperti Tampermonkey. Berjalan di dunia terpisah milik ekstensinya.
// WebView2 tidak menyediakan chrome.userScripts, dan di dunia ini `eval` serta <script> sebaris ditolak.
// Teks skripnya diserahkan ke KiosyBrowser, yang menjalankannya langsung lewat mesin web di bingkai yang sama.
(() => {
  if (globalThis.__madifySkrip) return;
  const NAME = 'madifyJalan';
  let sent = 0, acked = 0, held = [];
  const cb = new Map();
  const RAW = EventTarget.prototype.dispatchEvent;
  const done = (id, err) => {
    if (!cb.has(id)) return;
    const f = cb.get(id);
    cb.delete(id);
    if (err) console.error('KiosyBrowser:', err);
    // Selesai berurutan: yang di depannya mungkin belum dikabarkan.
    while (acked < sent && !cb.has(acked + 1)) acked++;
    f?.(err);
    // Pesan yang dilepas bisa memicu skrip baru; sisanya menunggu skrip itu, seperti urutan aslinya.
    while (held.length && acked >= sent) {
      const h = held.shift();
      Reflect.apply(RAW, h.on, [h.e]);
    }
  };
  // Minta Madify memasang fungsinya di halaman ini. Permintaannya dicegat dan tidak pernah keluar dari komputer.
  // Jawabannya datang setelah fungsinya terpasang. Timer hanya cadangan, karena di tab yang tidak terlihat timer
  // diperlambat sampai satu detik.
  let asked = null;
  const call = () => {
    if (typeof globalThis[NAME] === 'function') return;
    asked ??= fetch('https://madify.invalid/siap', { mode: 'no-cors', credentials: 'omit' }).catch(() => {}).then(() => { asked = null; });
  };
  // Skrip dikirim menurut urutan datangnya. `first`: kiriman pertama dari dunia ini.
  const line = [];
  let first = true;
  const pump = t => {
    if (typeof globalThis[NAME] === 'function') {
      for (const { id, main, code } of line.splice(0)) {
        globalThis[NAME](JSON.stringify({ id, main, first, code }));
        first = false;
        setTimeout(done, 15000, id);
      }
      return;
    }
    if (t >= 150) return line.splice(0).forEach(s => done(s.id, 'skrip tidak bisa dijalankan di bingkai ini'));
    if (t < 10 || t % 15 === 14) call();
    let on = true;
    const next = () => { if (on) on = false, pump(t + 1); };
    asked?.then(next);
    setTimeout(next, t < 50 ? 4 : 40);
  };
  const run = (main, code, f) => {
    const id = ++sent;
    cb.set(id, f);
    if (line.push({ id, main, code: main ? wrap(String(code)) : String(code) }) === 1) pump(0);
  };

  const slots = {};
  Object.defineProperty(globalThis, '__madifySkrip', { value: Object.freeze({ run, done, slots }) });
  call();

  // Pengelola skrip memasang penerima di `window` lalu mencopotnya sesaat kemudian, karena suntikan aslinya seketika.
  // Penerimanya dititipkan supaya skrip yang datang sedikit terlambat tetap sampai.
  const aim = /^\s*window\["([^"\\]+)"\]\s*=/;
  const keep = code => {
    const m = aim.exec(code), set = m && Object.getOwnPropertyDescriptor(globalThis, m[1])?.set;
    if (!set) return code;
    Object.defineProperty(slots, m[1], { configurable: true, set(v) { delete slots[m[1]]; Reflect.apply(set, globalThis, [v]); } });
    return `__madifySkrip.slots["${m[1]}"] =` + code.slice(m[0].length);
  };
  // Dijalankan di halaman: `defineProperty` hanya diganti selama `go`, lalu langsung dikembalikan.
  const host = (go, tag) => {
    const w = window, O = Object, real = O.defineProperty;
    const mine = function defineProperty(o, k, d) {
      if (o === w && typeof k === 'string' && d.set && !d.get && d.configurable) {
        real(w, tag + k, { __proto__: null, configurable: true, set(v) { delete w[tag + k]; d.set(v); } });
      }
      return real(o, k, d);
    };
    O.defineProperty = mine;
    try { go.call(w); } finally { if (O.defineProperty === mine) O.defineProperty = real; }
  };
  const tag = '_' + Math.random().toString(36).slice(2);
  const wrap = code => {
    const m = aim.exec(code);
    if (m) code = `window["${tag + m[1]}" in window ? "${tag + m[1]}" : "${m[1]}"] =` + code.slice(m[0].length);
    return `function(){(${host})(function(){${code}\n},"${tag}")}`;
  };

  // Hasil `eval` memang tidak kembali, tetapi pengelola skrip hanya memakai efeknya.
  try { globalThis.eval = code => (typeof code === 'string' ? run(false, keep(code)) : code); } catch {}

  const add = Node.prototype.appendChild;
  Node.prototype.appendChild = function (x) {
    const code = x instanceof HTMLScriptElement && !x.src && /^$|javascript|module/.test(x.type) ? x.textContent : '';
    if (!code) return Reflect.apply(add, this, [x]);
    run(true, code);
    return x;
  };
  // Pesan ke halaman ditahan sampai skrip yang dikirim sebelumnya sudah berjalan dan siap mendengar.
  EventTarget.prototype.dispatchEvent = function (e) {
    if (acked >= sent) return Reflect.apply(RAW, this, [e]);
    held.push({ on: this, e });
    return true;
  };
  // Bingkai kosong hanya dipakai untuk mengambil fungsi asli; di sini tidak bisa diisi skrip.
  const doc = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, 'contentDocument');
  Object.defineProperty(HTMLIFrameElement.prototype, 'contentDocument', {
    ...doc,
    get() { return /^javascript:/i.test(this.getAttribute('src') || '') ? null : Reflect.apply(doc.get, this, []); },
  });
})();
