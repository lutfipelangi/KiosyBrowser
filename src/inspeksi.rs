//! The DevTools window (F12, "Inspect") is opened by the web engine itself. Its window and initial settings are
//! matched with Madify here: title bar and panel colors, icon, size, and no Edge promotion page. Its language cannot be
//! changed: WebView2 only ships the English DevTools text.

use crate::gfx::cr;
use std::cell::{Cell, RefCell};
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// Dark, title bar color, and its text color.
    static COLORS: Cell<(bool, u32, u32)> = const { Cell::new((true, 0, 0xffffff)) };
    static LOOK: RefCell<String> = const { RefCell::new(String::new()) };
    static HOOK: Cell<(u32, [HWINEVENTHOOK; 2])> = const { Cell::new((0, [HWINEVENTHOOK(std::ptr::null_mut()); 2])) };
}

pub fn colors(dark: bool, bar: u32, text: u32) {
    COLORS.set((dark, bar, text));
}

/// Colors for the panels: background, toolbar, input, hover, text, dim text, accent, and the accent behind white text.
pub fn panels(dark: bool, c: [u32; 8]) {
    let names = ["page", "bar", "field", "hover", "text", "dim", "ac", "deep"];
    let vars: String = names.iter().zip(c).map(|(n, c)| format!("--m-{n}:#{:06x};", c & 0xffffff)).collect();
    // Another theme chosen inside DevTools, or one of the other brightness, is left alone.
    let when = if dark { ":root:root.theme-with-dark-background" } else { ":root:root:not(.theme-with-dark-background)" };
    // The element tree uses this one: the toolbar's color in the dark theme, the paper in the light one.
    let tree = if dark { "bar" } else { "page" };
    let css = format!("{when}{{{vars}--neutral-layer-l1:var(--m-{tree})!important;{PANELS}}}");
    let js = format!(
        "(()=>{{const c={};InspectorFrontendHost.getPreferences(p=>{{const t=(p.uiTheme||'').replace(/\"/g,'');\
         let s=document.getElementById('madify');if(!s){{s=document.createElement('style');s.id='madify';document.head.append(s)}}\
         s.textContent=['','dark','default','systemPreferred'].includes(t)?c:''}})}})()",
        serde_json::Value::from(css)
    );
    LOOK.set(js);
}

/// The script that colors the panels, run inside the DevTools page.
pub fn script() -> String {
    LOOK.with_borrow(|l| l.clone())
}

/// DevTools' own color variables; everything else in it is derived from these.
const PANELS: &str = "\
--sys-color-cdt-base-container:var(--m-page)!important;--sys-color-base-container:var(--m-page)!important;\
--sys-color-surface:var(--m-page)!important;--color-background:var(--m-page)!important;--color-grid-default:var(--m-page)!important;\
--color-background-elevation-0:var(--m-bar)!important;--color-background-elevation-1:var(--m-bar)!important;\
--color-background-elevation-2:var(--m-field)!important;--color-background-elevation-dark-only:var(--m-bar)!important;\
--sys-color-cdt-base:var(--m-bar)!important;--sys-color-base:var(--m-bar)!important;--sys-color-header-container:var(--m-bar)!important;\
--sys-color-base-container-elevated:var(--m-field)!important;--sys-color-neutral-container:var(--m-field)!important;\
--sys-color-omnibox-container:var(--m-field)!important;--app-color-toolbar-background:var(--m-bar)!important;\
--neutral-layer-l2:var(--m-bar)!important;--neutral-layer-l3:var(--m-page)!important;\
--neutral-layer-l4:var(--m-page)!important;--neutral-fill-rest:var(--m-field)!important;--neutral-fill-rest-l1:var(--m-field)!important;\
--neutral-fill-rest-l2:var(--m-field)!important;--neutral-fill-selected:var(--m-hover)!important;--neutral-fill-hover:var(--m-hover)!important;\
--neutral-fill-active:var(--m-hover)!important;--neutral-fill-stealth-hover:var(--m-hover)!important;\
--neutral-fill-stealth-active:var(--m-hover)!important;--neutral-fill-stealth-selected:var(--m-hover)!important;\
--tabbed-pane-tab-hover-fill:var(--m-hover)!important;--tabbed-pane-tab-selected-fill:var(--m-field)!important;\
--tabbed-pane-highlight:var(--m-ac)!important;--soft-context-menu-item-hover-fill:var(--m-hover)!important;\
--divider-color:var(--m-hover)!important;--sys-color-divider:var(--m-hover)!important;--color-details-hairline:var(--m-hover)!important;\
--sys-color-on-base-divider:var(--m-hover)!important;--dev-tools-background-readonly:var(--m-page)!important;\
--sys-color-on-surface:var(--m-text)!important;--color-text-primary:var(--m-text)!important;--neutral-foreground-rest:var(--m-text)!important;\
--neutral-foreground-hover:var(--m-text)!important;--neutral-foreground-active:var(--m-text)!important;\
--sys-color-on-surface-subtle:var(--m-dim)!important;--sys-color-on-surface-secondary:var(--m-dim)!important;\
--color-text-secondary:var(--m-dim)!important;--neutral-foreground-hint:var(--m-dim)!important;\
--sys-color-primary:var(--m-ac)!important;--sys-color-primary-bright:var(--m-ac)!important;--color-primary:var(--m-ac)!important;\
--color-primary-old:var(--m-ac)!important;--color-primary-variant:var(--m-ac)!important;--accent-foreground-rest:var(--m-ac)!important;\
--accent-foreground-hover:var(--m-ac)!important;--accent-foreground-active:var(--m-ac)!important;\
--accent-fill-rest:var(--m-deep)!important;--accent-fill-hover:var(--m-deep)!important;--accent-fill-active:var(--m-deep)!important;\
--accent-fill-selected:var(--m-deep)!important;--legacy-accent-color:var(--m-deep)!important;--legacy-selection-bg-color:var(--m-deep)!important;\
--sys-color-state-focus-ring:var(--m-ac)!important;--sys-color-tonal-outline:var(--m-ac)!important;\
--sys-color-tonal-container:color-mix(in srgb,var(--m-ac) 28%,var(--m-page))!important;--sys-color-on-tonal-container:var(--m-text)!important;\
--sys-color-state-header-hover:var(--m-hover)!important;--sys-color-state-on-header-hover:var(--m-text)!important;\
--color-scrollbar-other:var(--m-hover)!important;--color-scrollbar-other-hover:var(--m-dim)!important;";

/// DevTools starts in a window too narrow for its panels. The size is only set while it is still that one.
fn roomy(v: &mut serde_json::Value) -> bool {
    let at = &v["browser"]["app_window_placement"]["EdgeDevToolsApp"];
    let n = |k: &str| at[k].as_i64().unwrap_or(0);
    if at.is_object() && (n("right") - n("left"), n("bottom") - n("top")) != (640, 640) {
        return false;
    }
    let mut r = RECT::default();
    let dpi = unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        windows::Win32::UI::HiDpi::GetDpiForSystem().max(96) as i32
    };
    let [l, t, r, b] = [r.left, r.top, r.right, r.bottom].map(|x| x * 96 / dpi);
    if r - l < 700 || b - t < 500 {
        return false;
    }
    let (w, h) = ((r - l - 80).min(1160), (b - t - 60).min(740));
    let (x, y) = (l + (r - l - w) / 2, t + (b - t - h) / 2);
    v["browser"]["app_window_placement"]["EdgeDevToolsApp"] = serde_json::json!({
        "always_on_top": false, "maximized": false, "left": x, "top": y, "right": x + w, "bottom": y + h,
        "work_area_left": l, "work_area_top": t, "work_area_right": r, "work_area_bottom": b,
    });
    true
}

/// Dress up the DevTools window opened by the web engine process `pid`.
pub fn watch(pid: u32) {
    let (old, hooks) = HOOK.get();
    if old == pid || pid == 0 {
        return;
    }
    unsafe {
        for h in hooks.into_iter().filter(|h| !h.is_invalid()) {
            let _ = UnhookWinEvent(h);
        }
        // The title is sometimes only filled in after the window appears.
        let on = |e| SetWinEventHook(e, e, None, Some(event), pid, 0, WINEVENT_OUTOFCONTEXT);
        HOOK.set((pid, [on(EVENT_OBJECT_SHOW), on(EVENT_OBJECT_NAMECHANGE)]));
    }
}

unsafe extern "system" fn event(_: HWINEVENTHOOK, _: u32, hwnd: HWND, object: i32, child: i32, _: u32, _: u32) {
    if object != OBJID_WINDOW.0 || child != 0 {
        return;
    }
    let mut b = [0u16; 32];
    let n = GetWindowTextW(hwnd, &mut b) as usize;
    if !String::from_utf16_lossy(&b[..n]).starts_with("DevTools - ") || GetAncestor(hwnd, GA_ROOT) != hwnd {
        return;
    }
    let (dark, bar, text) = COLORS.get();
    let set = |what, v: u32| {
        let _ = DwmSetWindowAttribute(hwnd, what, &v as *const _ as *const _, 4);
    };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
    set(DWMWA_CAPTION_COLOR, cr(bar).0);
    set(DWMWA_TEXT_COLOR, cr(text).0);
    set(DWMWA_BORDER_COLOR, 0xffff_fffe);
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
    crate::app::post(crate::app::Ev::Inspector);
    if let Some(icon) = GetModuleHandleW(None).ok().and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _)).ok()) {
        for size in [ICON_SMALL, ICON_BIG] {
            let _ = PostMessageW(Some(hwnd), WM_SETICON, WPARAM(size as usize), LPARAM(icon.0 as isize));
        }
    }
}

/// Initial DevTools settings. The panel theme is only written when Madify's theme changes, so a choice made inside
/// DevTools is not overwritten. Called before the web engine starts.
pub fn prepare(root: &Path) {
    let file = root.join("Default").join("Preferences");
    if root.join("lockfile").exists() {
        return; // the engine is still running and will write the same file
    }
    let (dark, bar, _) = COLORS.get();
    let theme = if dark { "dark" } else { "default" };
    let mut v = match std::fs::read(&file) {
        Ok(b) => match serde_json::from_slice::<serde_json::Value>(&b) {
            Ok(v) if v.is_object() => v,
            _ => return, // do not touch files we do not recognize
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::json!({}),
        Err(_) => return,
    };
    // Every step on the way to a value must be an object.
    for k in ["browser", "devtools"] {
        if !v[k].is_object() {
            v[k] = serde_json::json!({});
        }
    }
    if !v["browser"]["app_window_placement"].is_object() {
        v["browser"]["app_window_placement"] = serde_json::json!({});
    }
    let sized = roomy(&mut v);
    let mark = format!("{theme} {bar:06x}");
    let old = v["devtools"]["preferences"]["madify"].as_str().map(String::from);
    if old.as_deref() == Some(&mark) && !sized {
        return;
    }
    // The web engine paints the title bar in its profile's theme color, which defaults to the blue Windows accent.
    if !v["browser"]["theme"].is_object() {
        v["browser"]["theme"] = serde_json::json!({});
    }
    let (seed, scheme) = ((0xff00_0000 | bar) as i32, if dark { 2 } else { 1 });
    let t = &mut v["browser"]["theme"];
    for k in ["user_color", "user_color2"] {
        t[k] = seed.into();
    }
    for k in ["color_scheme", "color_scheme2"] {
        t[k] = scheme.into();
    }
    t["color_variant2"] = 1.into();
    t["follows_system_colors"] = false.into();
    if !v["devtools"]["preferences"].is_object() {
        v["devtools"]["preferences"] = serde_json::json!({});
    }
    let p = &mut v["devtools"]["preferences"];
    p["madify"] = mark.into();
    // The value itself is JSON text.
    if old.as_deref().and_then(|o| o.split(' ').next()) != Some(theme) {
        p["uiTheme"] = format!("\"{theme}\"").into();
    }
    if old.is_none() {
        p["closeable-tabs"] = r#"{"welcome":false,"security":true,"heap-profiler":true,"resources":true,"lighthouse":true,"timeline":true,"network":true}"#.into();
        p["panel-selectedTab"] = "\"elements\"".into();
    }
    let tmp = file.with_extension("madify");
    let _ = std::fs::create_dir_all(root.join("Default"));
    if std::fs::write(&tmp, v.to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }
}
