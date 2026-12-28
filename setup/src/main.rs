//! Kiosy Browser's installer and uninstaller.
//! Draws a deep-space interface in Kiosy's signature turquoise/teal theme.
#![windows_subsystem = "windows"]
#![allow(dead_code)]

#[path = "../../src/gfx.rs"]
mod gfx;
#[path = "../../src/lang.rs"]
mod lang;
#[path = "../../src/scene.rs"]
mod scene;
mod work;

use gfx::*;
use lang::tr;
use std::cell::RefCell;
use std::cmp::Ordering::{Equal, Greater, Less};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const W: i32 = 820;
const H: i32 = 540;
// Tema warna Kiosy: Deep Space + Biru Tosca (Cyan/Teal)
const RED: u32 = 0xff08_91b2;   // Biru tosca tua
const GOLD: u32 = 0xff2d_d4bf;  // Biru tosca terang
const WHITE: u32 = 0xffffff;
const SOFT: u32 = 0xc2e0ec;
const SPACE_BG: u32 = 0x040b14;

#[derive(Clone, Copy, PartialEq)]
enum Hit { Close, Lang(usize), Opt(usize), Go, Cancel, Open }

#[derive(Clone, Copy, PartialEq)]
enum Mode { Install, Update, Remove }

#[derive(PartialEq)]
enum Page { Ready, Working, Done, Failed(String) }

enum Note { Step(f32), End(Result<PathBuf, String>) }

struct Setup {
    hwnd: HWND,
    dpi: i32,
    mode: Mode,
    page: Page,
    target: Option<PathBuf>,
    lang: usize,
    opts: [bool; 2],
    born: Instant,
    since: Instant,
    goal: f32,
    shown: f32,
    end: Option<Result<PathBuf, String>>,
    exe: Option<PathBuf>,
    old: Option<(String, std::cmp::Ordering)>,
    rx: Receiver<Note>,
    tx: std::sync::mpsc::Sender<Note>,
    hits: Vec<(RECT, Hit)>,
    hover: Option<Hit>,
    glow: f32,
    big: Font,
    head: Font,
    bold: Font,
    ui: Font,
    icon: Font,
}

thread_local!(static S: RefCell<Option<Setup>> = const { RefCell::new(None) });

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
fn bounce(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let f = |s: u32| ((a >> s & 255) as f32 + ((b >> s & 255) as f32 - (a >> s & 255) as f32) * t) as u32;
    f(16) << 16 | f(8) << 8 | f(0)
}
fn grow(r: &RECT, d: i32) -> RECT {
    RECT { left: r.left - d, top: r.top - d, right: r.right + d, bottom: r.bottom + d }
}
fn hash(n: u32, k: u32) -> f32 {
    let x = n.wrapping_mul(7919).wrapping_add(k.wrapping_mul(104_729));
    ((x ^ (x >> 13)).wrapping_mul(1274126177) % 10000) as f32 / 10000.0
}

impl Setup {
    fn s(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }

    fn start(&mut self) {
        self.page = Page::Working;
        self.since = Instant::now();
        (self.goal, self.shown) = (0.0, 0.0);
        let (tx, mode, o, lang, target) = (self.tx.clone(), self.mode, self.opts, self.lang, self.target.clone());
        std::thread::spawn(move || {
            let step = |v: f32| {
                let _ = tx.send(Note::Step(v));
            };
            let r = match (mode, target) {
                (Mode::Update, Some(exe)) => work::update(&exe, step),
                (Mode::Remove, _) => work::uninstall(o[0], step),
                _ => work::install(o[0], o[1], lang, step),
            };
            let _ = tx.send(Note::End(r));
        });
    }

    fn open_app(&mut self) {
        if let Some(e) = &self.exe {
            let _ = std::process::Command::new(e).spawn();
        }
        self.quit();
    }

    fn quit(&self) {
        let _ = unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    fn tick(&mut self) {
        while let Ok(n) = self.rx.try_recv() {
            match n {
                Note::Step(v) => self.goal = v,
                Note::End(r) => self.end = Some(r),
            }
        }
        if self.page == Page::Working {
            self.shown = (self.shown + 0.022).min(self.goal);
            let failed = matches!(self.end, Some(Err(_)));
            if failed || self.shown >= 1.0 && self.end.is_some() {
                match self.end.take() {
                    Some(Ok(p)) => {
                        self.exe = Some(p);
                        self.page = Page::Done;
                        if self.mode == Mode::Update {
                            self.open_app();
                        }
                    }
                    Some(Err(e)) => self.page = Page::Failed(e),
                    None => {}
                }
                self.since = Instant::now();
            }
        }
        self.glow = if self.hover.is_some() { (self.glow + 0.14).min(1.0) } else { 0.0 };
        let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
    }

    fn click(&mut self, h: Hit) {
        match h {
            Hit::Close | Hit::Cancel if self.page != Page::Working => self.quit(),
            Hit::Open => self.open_app(),
            Hit::Lang(i) => {
                self.lang = i;
                lang::set(i);
            }
            Hit::Opt(i) => self.opts[i] = !self.opts[i],
            Hit::Go => match (&self.page, self.mode) {
                (Page::Ready | Page::Failed(_), _) => self.start(),
                (Page::Done, Mode::Remove) => self.quit(),
                (Page::Done, _) => self.open_app(),
                _ => {}
            },
            _ => {}
        }
    }

    fn pill(&mut self, c: &Canvas, r: RECT, text: &str, hit: Hit, main: bool) {
        let g = if self.hover == Some(hit) { self.glow } else { 0.0 };
        let half = (r.bottom - r.top) / 2;
        if main {
            c.round2(&grow(&r, self.s(6)), half + self.s(6), ((0x26 as f32 + g * 60.0) as u32) << 24 | RED & WHITE, ((0x26 as f32 + g * 60.0) as u32) << 24 | GOLD & WHITE);
            c.round2(&grow(&r, (g * self.s(2) as f32) as i32), half + self.s(2), RED, GOLD);
        } else {
            c.round(&r, half, 0x5575_e6f0);
            c.round(&grow(&r, -self.s(1)), half - self.s(1), 0xff00_0000 | mix(0x0b1f2c, 0x163d52, g));
        }
        c.text(text, &r, &self.bold, WHITE, CENTER);
        self.hits.push((r, hit));
    }

    fn check(&mut self, c: &Canvas, x: i32, y: i32, w: i32, text: &str, i: usize) {
        let s = |v: i32| v * self.dpi / 96;
        let r = rect(x, y, w, s(40));
        let g = if self.hover == Some(Hit::Opt(i)) { self.glow } else { 0.0 };
        c.round(&r, s(20), 0xb8 << 24 | mix(0x081a24, 0x12394c, g));
        let b = rect(x + s(10), y + s(10), s(20), s(20));
        if self.opts[i] {
            c.round2(&b, s(7), RED, GOLD);
            c.text("\u{E73E}", &b, &self.icon, WHITE, CENTER);
        } else {
            c.round(&b, s(7), 0x55ff_ffff);
            c.round(&grow(&b, -s(2)), s(5), 0xff09_1824);
        }
        c.text(text, &RECT { left: b.right + s(10), right: r.right - s(8), ..r }, &self.ui, WHITE, LEFT);
        self.hits.push((r, Hit::Opt(i)));
    }

    fn paint_space(&self, c: &Canvas, w: i32, h: i32, t: f32) {
        let s = |v: i32| v * self.dpi / 96;
        let all = rect(0, 0, w, h);

        // 1. Latar belakang gradasi luar angkasa dalam bernuansa biru tosca gelap
        c.round2(&all, 0, 0xff02_070e, 0xff07_1d2b);

        // Nebula lembut biru tosca & cyan
        let neb1 = s(300);
        c.round(&rect(s(70) - neb1 / 2, s(110) - neb1 / 2, neb1, neb1), neb1 / 2, 0x14 << 24 | 0x06b6d4);
        let neb2 = s(320);
        c.round(&rect(w - s(80) - neb2 / 2, h - s(100) - neb2 / 2, neb2, neb2), neb2 / 2, 0x11 << 24 | 0x14b8a6);
        let neb3 = s(240);
        c.round(&rect(w / 2 - neb3 / 2, s(168) - neb3 / 2, neb3, neb3), neb3 / 2, 0x14 << 24 | 0x2dd4bf);

        // 2. Hanya planet/bulan kecil di kejauhan (senada biru tosca)
        let planets: [(f32, f32, i32, f32, f32, u32, u32); 2] = [
            (0.79, 0.21, 14, -0.012, 0.004, 0x67e8f9, 0x0a2533),
            (0.18, 0.78, 10, 0.015, -0.003, 0x5eead4, 0x082a2a),
        ];
        for (px, py, pr, vx, vy, c1, c2) in planets {
            let cx = ((px + t * vx).rem_euclid(1.2) - 0.1) * w as f32;
            let cy = ((py + t * vy).rem_euclid(1.2) - 0.1) * h as f32;
            let r = s(pr);
            c.round2(&rect(cx as i32 - r, cy as i32 - r, r * 2, r * 2), r, 0xd8 << 24 | c1, 0xd8 << 24 | c2);
        }

        // 3. Bintang bergerak (parallax & berkelap-kelip)
        let star_colors = [0xffffff, 0xcffafe, 0x99f6e4, 0xa5f3fc];
        for n in 0..200u32 {
            let bx = hash(n, 1);
            let by = hash(n, 2);
            let spd = 0.006 + hash(n, 3) * 0.022;
            let ang = hash(n, 4) * std::f32::consts::TAU;
            let x = (bx + t * spd * ang.cos()).rem_euclid(1.0) * w as f32;
            let y = (by + t * spd * ang.sin()).rem_euclid(1.0) * h as f32;
            let tw = (t * (1.2 + hash(n, 5) * 2.8) + hash(n, 6) * 6.28).sin() * 0.5 + 0.5;
            let a = (60.0 + tw * 195.0) as u32;
            let d = s(1) + if hash(n, 7) > 0.88 { s(2) } else if hash(n, 7) > 0.55 { s(1) } else { 0 };
            let col = star_colors[(n as usize) % star_colors.len()];
            c.round(&rect(x as i32, y as i32, d, d), d / 2, (a << 24) | col);
        }

        // 4. Sinar laser dari segala penjuru dengan tempo tidak sama (nuansa biru tosca)
        let laser_colors = [0x2dd4bf, 0x22d3ee, 0xffffff, 0x06b6d4];
        for n in 0..10u32 {
            let period = 1.6 + hash(n, 10) * 3.4;
            let phase = (t / period + hash(n, 11)).fract();
            if phase > 0.45 {
                continue;
            }
            let p = phase / 0.45;
            let edge = n % 4;
            let (sx, sy, ex, ey) = match edge {
                0 => (hash(n, 12) * w as f32, -20.0, hash(n, 13) * w as f32, h as f32 + 20.0),
                1 => (w as f32 + 20.0, hash(n, 12) * h as f32, -20.0, hash(n, 13) * h as f32),
                2 => (hash(n, 12) * w as f32, h as f32 + 20.0, hash(n, 13) * w as f32, -20.0),
                _ => (-20.0, hash(n, 12) * h as f32, w as f32 + 20.0, hash(n, 13) * h as f32),
            };
            let col = laser_colors[(n as usize) % laser_colors.len()];
            let head_a = ((1.0 - p) * 230.0) as u32;
            for k in 0..12 {
                let tail = (p - k as f32 * 0.012).clamp(0.0, 1.0);
                let lx = sx + (ex - sx) * tail;
                let ly = sy + (ey - sy) * tail;
                let a = (head_a * (12 - k) as u32) / 12;
                let d = if k == 0 { s(3) } else { s(2) };
                c.round(&rect(lx as i32, ly as i32, d, d), d / 2, (a << 24) | col);
            }
        }
    }

    fn paint(&mut self, dc: HDC) {
        let dpi = self.dpi;
        let s = move |v: i32| v * dpi / 96;
        let (w, h) = (s(W), s(H));
        let buf = Surface::new(dc, w, h);
        let c = Canvas::new(&buf);
        let all = rect(0, 0, w, h);
        c.fill(&all, SPACE_BG);
        self.hits.clear();
        let t = self.born.elapsed().as_secs_f32();

        // Gambar luar angkasa dalam
        self.paint_space(&c, w, h, t);

        // Logo burung kolibri dengan aura glow biru tosca & cincin progres
        let (cx, cy) = (w / 2, s(168));
        let grow_in = bounce((t - 0.1) / 0.7);
        if t > 0.1 {
            let pulse = 1.0 + (t * 2.2).sin() * 0.035;
            for q in 1..=5 {
                let r = (s(30 + q * 18) as f32 * grow_in * pulse) as i32;
                let col = if self.mode == Mode::Remove && self.page == Page::Done { 0x6b7b99 } else { GOLD & WHITE };
                c.round(&rect(cx - r, cy - r, r * 2, r * 2), r, 0x12 << 24 | col);
            }
            let d = (s(108) as f32 * grow_in).max(2.0) as i32;
            c.logo(cx - d / 2, cy - d / 2, d);
        }
        if self.page == Page::Working || self.page == Page::Done {
            let r = s(94);
            let ring = rect(cx - r, cy - r, r * 2, r * 2);
            c.arc(&ring, s(6), 0x35ff_ffff, 0.0, 360.0);
            let part = if self.page == Page::Done { 1.0 } else { self.shown };
            if part > 0.0 {
                c.arc(&ring, s(6), GOLD, -90.0, 360.0 * part);
            }
            if self.page == Page::Done {
                let p = self.since.elapsed().as_secs_f32() / 1.1;
                if p < 1.0 {
                    let r = r + (s(260) as f32 * ease(p)) as i32;
                    c.arc(&rect(cx - r, cy - r, r * 2, r * 2), s(4), (((1.0 - p) * 180.0) as u32) << 24 | GOLD & WHITE, 0.0, 360.0);
                }
            }
        }

        // Teks judul & subjudul
        let gone = self.mode == Mode::Remove;
        let (title, sub): (&str, String) = match (&self.page, self.mode) {
            (Page::Ready, Mode::Remove) => (tr("Copot Kiosy Browser"), tr("Aplikasi dan pintasannya akan dihapus dari komputer ini").into()),
            (Page::Ready, _) => match &self.old {
                None => (tr("Pasang Kiosy Browser"), tr("Browser ringan yang ditulis dengan Rust").into()),
                Some((v, o)) => {
                    let new = env!("CARGO_PKG_VERSION");
                    let v: &str = if v.is_empty() { "?" } else { v };
                    match o {
                        Less => (tr("Perbarui Kiosy Browser"), lang::trf("Versi {} terpasang, versi {} siap dipasang", &[&v, &new])),
                        Equal => (tr("Kiosy Browser sudah terpasang"), lang::trf("Versi {}, sama dengan installer ini", &[&v])),
                        Greater => (tr("Kiosy Browser sudah terpasang"), lang::trf("Versi {} lebih baru dari installer ini ({})", &[&v, &new])),
                    }
                }
            },
            (Page::Working, Mode::Remove) => (tr("Menghapus Kiosy Browser…"), format!("{:.0}%", self.shown * 100.0)),
            (Page::Working, Mode::Update) => (tr("Memperbarui Kiosy Browser…"), format!("{:.0}%", self.shown * 100.0)),
            (Page::Working, _) if self.old.is_some() => (tr("Memperbarui Kiosy Browser…"), format!("{:.0}%", self.shown * 100.0)),
            (Page::Working, _) => (tr("Memasang Kiosy Browser…"), format!("{:.0}%", self.shown * 100.0)),
            (Page::Done, Mode::Remove) => (
                tr("Kiosy Browser sudah dicopot"),
                if self.opts[0] { tr("Terima kasih sudah memakai Kiosy Browser") } else { tr("Data kamu tetap disimpan di komputer ini") }.into(),
            ),
            (Page::Done, _) => (
                tr("Kiosy Browser siap dipakai"),
                if work::has_webview() { tr("Selamat menjelajah") } else { tr("Perlu WebView2 Runtime dari Microsoft untuk membuka situs") }.into(),
            ),
            (Page::Failed(e), _) => (if gone { tr("Pencopotan gagal") } else { tr("Pemasangan gagal") }, tr(e).into()),
        };
        let p = ease((t - 0.35) / 0.6);
        let dy = (s(22) as f32 * (1.0 - p)) as i32;
        if p > 0.0 {
            c.text(title, &rect(0, s(282) + dy, w, s(48)), &self.big, mix(SPACE_BG, WHITE, p), CENTER);
            let f = if self.page == Page::Working { &self.head } else { &self.ui };
            c.text(&sub, &rect(s(20), s(330) + dy, w - s(40), s(28)), f, mix(SPACE_BG, SOFT, p), CENTER);
        }

        // Opsi & tombol
        if p > 0.4 {
            match (&self.page, self.mode) {
                (Page::Ready, Mode::Remove) => {
                    let text = tr("Hapus juga bookmark, riwayat, dan pengaturan");
                    let ow = c.text_width(text, &self.ui) + s(60);
                    self.check(&c, cx - ow / 2, s(374), ow, text, 0);
                    self.pill(&c, rect(cx - s(206), s(440), s(200), s(48)), tr("Copot"), Hit::Go, true);
                    self.pill(&c, rect(cx + s(6), s(440), s(200), s(48)), tr("Tidak jadi"), Hit::Cancel, false);
                }
                (Page::Ready, _) if self.old.is_some() => {
                    let less = matches!(self.old, Some((_, Less)));
                    let newer = matches!(self.old, Some((_, Greater)));
                    let (go, open) = (rect(cx - s(206), s(420), s(200), s(48)), rect(cx + s(6), s(420), s(200), s(48)));
                    if newer {
                        self.pill(&c, rect(cx - s(110), s(420), s(220), s(48)), tr("Buka Kiosy Browser"), Hit::Open, true);
                    } else if less {
                        self.pill(&c, go, tr("Perbarui"), Hit::Go, true);
                        self.pill(&c, open, tr("Buka Kiosy Browser"), Hit::Open, false);
                    } else {
                        self.pill(&c, go, tr("Buka Kiosy Browser"), Hit::Open, true);
                        self.pill(&c, open, tr("Pasang ulang"), Hit::Go, false);
                    }
                }
                (Page::Ready, _) => {
                    let (a, b) = (tr("Pintasan di desktop"), tr("Pintasan di menu Start"));
                    let (aw, bw) = (c.text_width(a, &self.ui) + s(60), c.text_width(b, &self.ui) + s(60));
                    let x = cx - (aw + bw + s(12)) / 2;
                    self.check(&c, x, s(374), aw, a, 0);
                    self.check(&c, x + aw + s(12), s(374), bw, b, 1);
                    self.pill(&c, rect(cx - s(110), s(440), s(220), s(48)), tr("Pasang sekarang"), Hit::Go, true);
                }
                (Page::Done, Mode::Remove) => self.pill(&c, rect(cx - s(100), s(420), s(200), s(48)), tr("Tutup"), Hit::Go, true),
                (Page::Done, _) => self.pill(&c, rect(cx - s(110), s(420), s(220), s(48)), tr("Buka Kiosy Browser"), Hit::Go, true),
                (Page::Failed(_), _) => self.pill(&c, rect(cx - s(100), s(420), s(200), s(48)), tr("Coba lagi"), Hit::Go, true),
                _ => {}
            }
        }

        // Pilihan bahasa kiri atas & tombol tutup kanan atas
        if self.page == Page::Ready {
            let mut x = s(20);
            for (i, (name, _)) in lang::LANGS.iter().enumerate() {
                let lw = c.text_width(name, &self.ui) + s(24);
                let r = rect(x, s(18), lw, s(30));
                if self.lang == i {
                    c.round2(&r, s(15), RED, GOLD);
                } else {
                    let g = if self.hover == Some(Hit::Lang(i)) { self.glow } else { 0.0 };
                    c.round(&r, s(15), ((90.0 + g * 90.0) as u32) << 24 | 0x0b1c29);
                }
                c.text(name, &r, &self.ui, WHITE, CENTER);
                self.hits.push((r, Hit::Lang(i)));
                x += lw + s(6);
            }
        }
        if self.page != Page::Working {
            let r = rect(w - s(50), s(16), s(34), s(34));
            let g = if self.hover == Some(Hit::Close) { self.glow } else { 0.0 };
            c.round(&r, s(17), ((90.0 + g * 140.0) as u32) << 24 | mix(0x0b1c29, 0xe0263c, g));
            c.text("\u{E8BB}", &r, &self.icon, WHITE, CENTER);
            self.hits.push((r, Hit::Close));
        }
        c.text(concat!("Kiosy Browser ", env!("CARGO_PKG_VERSION")), &rect(0, h - s(34), w, s(24)), &self.ui, 0x7ba0b0, CENTER);
        drop(c);
        buf.copy_to(dc, 0, 0);
    }

    fn at(&self, x: i32, y: i32) -> Option<Hit> {
        let x = gfx::side_x(x, 1, W * self.dpi / 96);
        self.hits.iter().rev().find(|(r, _)| hit(r, x, y)).map(|(_, h)| *h)
    }
}

fn with(f: impl FnOnce(&mut Setup)) {
    S.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            if let Some(s) = s.as_mut() {
                f(s);
            }
        }
    });
}

extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
    unsafe {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                with(|s| s.paint(dc));
                let _ = EndPaint(hwnd, &ps);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_TIMER => with(|s| s.tick()),
            WM_MOUSEMOVE => with(|s| {
                let h = s.at(x, y);
                if h != s.hover {
                    (s.hover, s.glow) = (h, 0.0);
                }
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
            }),
            WM_MOUSELEAVE => with(|s| s.hover = None),
            WM_LBUTTONDOWN => {
                let mut empty = false;
                with(|s| empty = s.at(x, y).is_none());
                if empty {
                    let _ = ReleaseCapture();
                    SendMessageW(hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
                }
            }
            WM_LBUTTONUP => with(|s| {
                if let Some(h) = s.at(x, y) {
                    s.click(h);
                }
            }),
            WM_KEYDOWN => with(|s| match VIRTUAL_KEY(wp.0 as u16) {
                VK_RETURN if s.mode != Mode::Remove || s.page == Page::Done => {
                    let open = s.page == Page::Ready && matches!(s.old, Some((_, Equal | Greater)));
                    s.click(if open { Hit::Open } else { Hit::Go });
                }
                VK_ESCAPE => s.click(Hit::Cancel),
                _ => {}
            }),
            WM_CLOSE => {
                let mut busy = false;
                with(|s| busy = s.page == Page::Working);
                if !busy {
                    let _ = DestroyWindow(hwnd);
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    LRESULT(0)
}

fn run_silent(mode: Mode, target: Option<PathBuf>) -> i32 {
    let done = match mode {
        Mode::Remove => work::uninstall(false, |_| ()),
        Mode::Update => work::update(&target.unwrap_or_default(), |_| ()),
        Mode::Install => {
            let old = work::installed();
            if old.as_ref().is_some_and(|(_, v)| work::order(v) > work::order(env!("CARGO_PKG_VERSION"))) {
                return 3;
            }
            work::install(old.is_none(), old.is_none(), 0, |_| ())
        }
    };
    match done {
        Ok(_) => 0,
        Err(e) if e == work::BUSY => 2,
        Err(_) => 1,
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let has = |n: &str| args.iter().position(|a| a == n);
    let mode = if has("--uninstall").is_some() { Mode::Remove } else if has("--update").is_some() { Mode::Update } else { Mode::Install };
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("--silent") || a.eq_ignore_ascii_case("/S"));
    work::tidy();
    if silent {
        std::process::exit(run_silent(mode, has("--update").and_then(|i| args.get(i + 1)).map(PathBuf::from)));
    }
    if mode == Mode::Remove && work::move_to_temp() {
        return;
    }
    let target = has("--update").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let lang = [target.as_ref().and_then(|t| Some(t.parent()?.join("data"))), Some(work::data())]
        .into_iter()
        .flatten()
        .find_map(|d| std::fs::read_to_string(d.join("pengaturan.json")).ok())
        .and_then(|t| t.split("\"lang\":").nth(1)?.trim_start().chars().next()?.to_digit(10))
        .map_or_else(lang::first, |n| n as usize);
    lang::set(lang);
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        startup();
        let inst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = w!("Kiosy BrowserSetup");
        RegisterClassW(&WNDCLASSW {
            hInstance: inst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(inst), PCWSTR(1 as _)).unwrap_or_default(),
            lpszClassName: class,
            lpfnWndProc: Some(proc),
            style: CS_DROPSHADOW,
            ..Default::default()
        });
        let dpi = GetDpiForSystem() as i32;
        let (w, h) = (W * dpi / 96, H * dpi / 96);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let title = HSTRING::from(tr(if mode == Mode::Remove { "Copot Kiosy Browser" } else { "Pasang Kiosy Browser" }));
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_APPWINDOW, class, &title, WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            (sw - w) / 2, (sh - h) / 2, w, h, None, None, Some(inst), None,
        ) else { return };
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4);
        let (tx, rx) = channel();
        let found = if mode == Mode::Install { work::installed() } else { None };
        let old = found.as_ref().map(|(_, v)| (v.clone(), work::order(v).cmp(&work::order(env!("CARGO_PKG_VERSION")))));
        let exe = found.map(|f| f.0);
        let shortcuts = mode == Mode::Install && old.is_none();
        let f = |px: i32, weight: i32, icon: bool| Font::new(px * dpi / 96, weight, icon);
        S.set(Some(Setup {
            hwnd, dpi, mode, page: Page::Ready, target, lang,
            opts: [shortcuts; 2],
            born: Instant::now(), since: Instant::now(), goal: 0.0, shown: 0.0, end: None, exe, old, rx, tx,
            hits: vec![], hover: None, glow: 0.0,
            big: f(32, 300, false), head: f(18, 400, false), bold: f(14, 400, false), ui: f(13, 400, false), icon: f(11, 400, true),
        }));
        if mode == Mode::Update {
            with(|s| s.start());
        }
        SetTimer(Some(hwnd), 1, 16, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        S.set(None);
    }
}
