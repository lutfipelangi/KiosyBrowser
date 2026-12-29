//! Notifications from websites and from Madify, shown by Windows itself: in the corner of the screen and in the
//! notification center.
use crate::app::{Ev, WM_NOTE};
use crate::engine;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Notification;
use windows::core::{h, Result, HSTRING};
use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::TypedEventHandler;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::UI::Notifications::{NotificationSetting, ToastDismissalReason, ToastDismissedEventArgs, ToastNotification, ToastNotificationManager, ToastNotifier};

/// The name Windows knows Madify by. The uninstaller removes its registry key.
const APP: &str = "Madriztra.Madify";
/// Older ones stay on the screen, but clicking them no longer opens their tab.
const KEEP: usize = 60;

struct Note {
    n: usize,
    tag: String,
    from: From,
    toast: ToastNotification,
}

thread_local! {
    static NOTES: RefCell<Vec<Note>> = const { RefCell::new(Vec::new()) };
    static WINDOWS: RefCell<Option<ToastNotifier>> = const { RefCell::new(None) };
    static NEXT: Cell<usize> = const { Cell::new(0) };
}

/// Who made a notification, and so who hears what became of it.
pub enum From {
    /// A page, in this tab.
    Page(u64, ICoreWebView2Notification),
    /// The background worker of a site, with the notification's number there.
    Worker(u64, engine::Worker, String),
    /// Madify itself, about a downloaded file or anything else.
    Own(Option<PathBuf>),
}

impl From {
    fn tell(&self, what: Fate) {
        match (self, what) {
            (From::Page(_, w), _) => unsafe {
                let _ = match what {
                    Fate::Shown => w.ReportShown(),
                    Fate::Clicked => w.ReportClicked(),
                    Fate::Closed => w.ReportClosed(),
                };
            },
            (From::Worker(_, w, k), Fate::Clicked | Fate::Closed) => w.answer(k, what == Fate::Clicked),
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Fate {
    Shown,
    Clicked,
    Closed,
}

/// Where a click leads.
pub enum Goal {
    Tab(u64),
    File(PathBuf),
    Madify,
}

/// What is to be shown.
pub struct Message {
    pub from: From,
    pub origin: String,
    pub title: String,
    pub body: String,
    pub tag: String,
    pub silent: bool,
}

/// Tell Windows our name and icon, once per run.
fn windows(dir: &Path) -> Result<ToastNotifier> {
    if let Some(w) = WINDOWS.with_borrow(|w| w.clone()) {
        return Ok(w);
    }
    let icon = dir.join("notifikasi.png");
    if !icon.exists() {
        let _ = std::fs::write(&icon, include_bytes!("../assets/icon.png"));
    }
    let key = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{APP}"));
    for (name, v) in [(h!("DisplayName"), "Kiosy Browser".to_string()), (h!("IconUri"), icon.display().to_string())] {
        let v: Vec<u16> = v.encode_utf16().chain([0]).collect();
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &key, name, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2) }.ok()?;
    }
    let w = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP))?;
    WINDOWS.set(Some(w.clone()));
    Ok(w)
}

/// The user or the administrator turned notifications off in Windows, for Madify or for every program.
pub fn off(dir: &Path) -> bool {
    windows(dir).and_then(|w| w.Setting()).is_ok_and(|s| s != NotificationSetting::Enabled)
}

/// Text for XML. Control characters are not allowed there at all, not even escaped.
fn plain(s: &str, max: usize) -> String {
    let mut out = String::new();
    for c in s.chars().filter(|c| !c.is_control() || *c == '\n').filter(|c| !matches!(c, '\u{fffe}' | '\u{ffff}')).take(max) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn xml(m: &Message, host: &str, icon: Option<&Path>) -> String {
    let logo = icon.map_or(String::new(), |p| format!("<image placement=\"appLogoOverride\" src=\"{}\"/>", plain(&p.display().to_string(), 400)));
    let from = if host.is_empty() { String::new() } else { format!("<text placement=\"attribution\">{}</text>", plain(host, 100)) };
    let quiet = if m.silent { "<audio silent=\"true\"/>" } else { "" };
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>{from}{logo}</binding></visual>{quiet}</toast>",
        plain(&m.title, 200), plain(&m.body, 600),
    )
}

/// `icon`: the site's saved logo, if there is one.
pub fn show(hwnd: HWND, dir: &Path, m: Message, host: &str, icon: Option<&Path>) -> Result<()> {
    let to = windows(dir)?;
    let doc = XmlDocument::new()?;
    doc.LoadXml(&HSTRING::from(xml(&m, host, icon)))?;
    let toast = ToastNotification::CreateToastNotification(&doc)?;
    let n = NEXT.get() + 1;
    NEXT.set(n);
    // These arrive on a thread of Windows; only the number of the notification crosses over.
    let to_app = hwnd.0 as isize;
    let tell = move |clicked: isize| {
        let _ = unsafe { PostMessageW(Some(HWND(to_app as _)), WM_NOTE, WPARAM(n), LPARAM(clicked)) };
    };
    toast.Activated(&TypedEventHandler::new(move |_, _| {
        tell(1);
        Ok(())
    }))?;
    toast.Dismissed(&TypedEventHandler::<_, ToastDismissedEventArgs>::new(move |_, a| {
        // After a time-out it is still in the notification center and can be clicked there.
        if a.as_ref().is_some_and(|a| a.Reason() == Ok(ToastDismissalReason::UserCanceled)) {
            tell(0);
        }
        Ok(())
    }))?;
    // A message with the same tag from the same site replaces the previous one.
    let tag = if m.tag.is_empty() { String::new() } else { format!("{} {}", m.origin, m.tag) };
    if !tag.is_empty() {
        close(|o| o.tag == tag);
    }
    to.Show(&toast)?;
    m.from.tell(Fate::Shown);
    NOTES.with_borrow_mut(|l| {
        if l.len() >= KEEP {
            l.remove(0);
        }
        l.push(Note { n, tag, from: m.from, toast });
    });
    Ok(())
}

/// Take the matching notifications off the screen.
fn close(which: impl Fn(&Note) -> bool) {
    let gone: Vec<Note> = NOTES.with_borrow_mut(|l| {
        let (gone, stay) = std::mem::take(l).into_iter().partition(|n| which(n));
        *l = stay;
        gone
    });
    for o in gone {
        if let Some(w) = WINDOWS.with_borrow(|w| w.clone()) {
            let _ = w.Hide(&o.toast);
        }
        o.from.tell(Fate::Closed);
    }
}

/// The page itself withdrew this one.
pub fn withdraw(web: &ICoreWebView2Notification) {
    close(|n| matches!(&n.from, From::Page(_, w) if w == web));
}

/// The same for a worker's notification.
pub fn withdraw_worker(origin: &str, key: &str) {
    close(|n| matches!(&n.from, From::Worker(_, w, k) if k == key && w.origin == origin));
}

/// The answer from Windows, and what to open when the notification was clicked.
pub fn answer(n: usize, clicked: bool) -> Option<Goal> {
    let o = NOTES.with_borrow_mut(|l| l.iter().position(|o| o.n == n).map(|i| l.remove(i)))?;
    o.from.tell(if clicked { Fate::Clicked } else { Fate::Closed });
    clicked.then_some(match o.from {
        From::Page(t, _) | From::Worker(t, ..) => Goal::Tab(t),
        From::Own(Some(f)) => Goal::File(f),
        From::Own(None) => Goal::Madify,
    })
}

/// Without Madify a click would do nothing, so nothing stays behind in the notification center.
pub fn clear() {
    close(|_| true);
}

/// `https://example.com` from a full address.
pub fn origin(url: &str) -> Option<&str> {
    let start = url.find("://")? + 3;
    let end = url[start..].find(['/', '?', '#']).map_or(url.len(), |i| start + i);
    (end > start && url.starts_with("http")).then_some(&url[..end])
}

pub fn from_window(n: usize, clicked: isize) -> Ev {
    Ev::NoteAnswer(n, clicked != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_safe_in_xml() {
        assert_eq!(plain("<b>\"A&B\"</b>\u{1}\u{ffff}\n1", 99), "&lt;b&gt;&quot;A&amp;B&quot;&lt;/b&gt;\n1");
        assert_eq!(plain("abcdef", 3), "abc");
    }

    #[test]
    fn origins() {
        assert_eq!(origin("https://web.whatsapp.com/a?b#c"), Some("https://web.whatsapp.com"));
        assert_eq!(origin("http://127.0.0.1:80"), Some("http://127.0.0.1:80"));
        assert_eq!(origin("kiosy://home"), None);
        assert_eq!(origin("https://"), None);
    }
}
