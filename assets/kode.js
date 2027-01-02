// Mengambil skrip yang didaftarkan sebagai teks (bukan berkas) dari ekstensinya, lalu menjalankannya.
(() => {
  if (globalThis.__kiosyKode) return;
  Object.defineProperty(globalThis, '__kiosyKode', { value: true });
  const at = (when, f) => {
    if (when === 'document_start' || document.readyState === 'complete') return f();
    if (when === 'document_end') return document.readyState === 'loading' ? document.addEventListener('DOMContentLoaded', f, { once: true }) : f();
    addEventListener('load', f, { once: true });
  };
  const p = chrome.runtime.connect({ name: 'kiosy-skrip' });
  p.onMessage.addListener(m => {
    if (!m?.kiosySkrip) return;
    p.disconnect();
    for (const s of m.kiosySkrip) at(s.runAt, () => s.code.forEach(c => __kiosySkrip.run(s.main, c)));
  });
})();
