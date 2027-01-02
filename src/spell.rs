//! Spelling suggestions for the page's right-click menu, from the dictionaries that Windows already has.
use webview2_com::take_pwstr;
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::Globalization::{GetUserDefaultLocaleName, ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

/// `text` when it is one word that can be looked up.
pub fn word(text: &str) -> Option<&str> {
    let ok = (2..=40).contains(&text.chars().count()) && text.chars().all(|c| c.is_alphabetic() || matches!(c, '\'' | '’' | '-')) && text.chars().next().is_some_and(char::is_alphabetic);
    ok.then_some(text)
}

/// Better spellings of `word`, best first. Empty when a dictionary knows the word or when there is none.
pub fn suggest(word: &str, max: usize) -> Vec<String> {
    unsafe { look_up(word, max) }.unwrap_or_default()
}

unsafe fn look_up(word: &str, max: usize) -> windows::core::Result<Vec<String>> {
    let all: ISpellCheckerFactory = CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)?;
    let mut own = [0u16; 85];
    let n = GetUserDefaultLocaleName(&mut own).max(1) as usize - 1;
    let mut tags = vec![String::from_utf16_lossy(&own[..n])];
    if tags[0] != "en-US" {
        tags.push("en-US".into());
    }
    let word = HSTRING::from(word);
    let mut books: Vec<ISpellChecker> = Vec::new();
    for t in tags {
        let t = HSTRING::from(t);
        if !all.IsSupported(&t).is_ok_and(|b| b.as_bool()) {
            continue;
        }
        let Ok(book) = all.CreateSpellChecker(&t) else { continue };
        let mut wrong = None;
        let _ = book.Check(&word)?.Next(&mut wrong);
        if wrong.is_none() {
            return Ok(Vec::new());
        }
        books.push(book);
    }
    let mut out: Vec<String> = Vec::new();
    for b in books {
        let list = b.Suggest(PCWSTR(word.as_ptr()))?;
        loop {
            let (mut p, mut got) = ([PWSTR::null()], 0);
            if list.Next(&mut p, Some(&mut got)).is_err() || got == 0 || out.len() >= max {
                break;
            }
            let s = take_pwstr(p[0]);
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_word_only() {
        assert_eq!(word("helo"), Some("helo"));
        assert_eq!(word("don't"), Some("don't"));
        for t in ["", "a", "two words", "abc123", "-dash", "https://x.y"] {
            assert_eq!(word(t), None, "{t}");
        }
    }
}
