//! Import cookies from another browser's profile, so a session you are signed in to survives the move to Kiosy.
//!
//! Cookie files are locked while that browser runs, so a copy is read instead. Chromium stores its cookie values
//! encrypted with a key that only the current Windows account can unlock (DPAPI), exactly as that browser does;
//! Firefox keeps them in plain text. Everything is read and decrypted on this computer, for the account that is
//! already signed in, and nothing is sent anywhere. Values are never logged.

use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::Security::Cryptography::{
    BCryptCloseAlgorithmProvider, BCryptDecrypt, BCryptDestroyKey, BCryptGenerateSymmetricKey, BCryptOpenAlgorithmProvider, BCryptSetProperty, CryptUnprotectData, BCRYPT_AES_ALGORITHM, BCRYPT_ALG_HANDLE,
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO, BCRYPT_CHAINING_MODE, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS, CRYPT_INTEGER_BLOB,
};

/// One cookie ready to be added to the web engine.
pub struct Cookie {
    /// The cookie's domain, which may start with a dot for a whole domain.
    pub host: String,
    pub name: String,
    pub value: String,
    pub path: String,
    /// Seconds since the Unix epoch, or 0 for a cookie that lasts only for the session.
    pub expires: f64,
    pub secure: bool,
    pub http_only: bool,
    /// 0 none, 1 lax, 2 strict, as the web engine numbers them.
    pub same_site: i32,
}

/// Every readable cookie from one browser profile. Empty when there is nothing to read.
pub fn from_profile(dir: &Path, tmp: &Path) -> Vec<Cookie> {
    if dir.join("cookies.sqlite").is_file() {
        return firefox(&dir.join("cookies.sqlite"), tmp);
    }
    // Chromium keeps the cookies next to the profile; newer versions moved them into a `Network` folder.
    let db = [dir.join("Network").join("Cookies"), dir.join("Cookies")].into_iter().find(|p| p.is_file());
    let Some(db) = db else { return Vec::new() };
    // `Local State` holds the key, in the User Data folder above the profile (Opera keeps it beside the profile).
    let key = [dir, dir.parent().unwrap_or(dir)].into_iter().find_map(|d| chromium_key(&d.join("Local State")));
    let Some(key) = key else { return Vec::new() };
    chromium(&db, tmp, &key)
}

/// The AES key a Chromium browser uses for its cookies, from its `Local State` file. None when the key is bound to
/// that browser (Chrome 127 and later wrap it so only the browser itself can unlock it) or cannot be read.
fn chromium_key(local_state: &Path) -> Option<[u8; 32]> {
    let state: serde_json::Value = serde_json::from_slice(&std::fs::read(local_state).ok()?).ok()?;
    let raw = base64_decode(state["os_crypt"]["encrypted_key"].as_str()?)?;
    // "DPAPI" marks a key that the account can unlock; "APPB" marks a browser-bound key, which Kiosy cannot.
    let blob = raw.strip_prefix(b"DPAPI")?;
    let key = unsafe { dpapi(blob) }?;
    key.try_into().ok()
}

fn chromium(db: &Path, tmp: &Path, key: &[u8; 32]) -> Vec<Cookie> {
    let sql = "SELECT host_key, name, value, encrypted_value, path, CAST(expires_utc AS TEXT), is_secure, is_httponly, samesite FROM cookies";
    let rows = with_copy(db, tmp, |f| unsafe { rows(f, sql, 9, 3) }).flatten().unwrap_or_default();
    let mut out = Vec::new();
    for r in rows {
        let text = |i: usize| String::from_utf8_lossy(&r[i]).into_owned();
        let plain = text(2);
        let value = if !plain.is_empty() { plain } else { own_value(decrypt_value(&r[3], key), &r[0]) };
        if value.is_empty() && r[3].is_empty() {
            continue;
        }
        if value.is_empty() {
            continue; // could not be decrypted, so there is nothing useful to move
        }
        // Chromium counts microseconds since 1601; 0 means a session cookie.
        let micros: i64 = text(5).parse().unwrap_or(0);
        let expires = if micros > 0 { micros as f64 / 1_000_000.0 - 11_644_473_600.0 } else { 0.0 };
        out.push(Cookie {
            host: text(0),
            name: text(1),
            value,
            path: text(4),
            expires,
            secure: text(6) != "0",
            http_only: text(7) != "0",
            same_site: same_site(text(8).parse().unwrap_or(-1)),
        });
    }
    out
}

fn firefox(db: &Path, tmp: &Path) -> Vec<Cookie> {
    let sql = "SELECT host, name, value, path, CAST(expiry AS TEXT), isSecure, isHttpOnly, sameSite FROM moz_cookies";
    let rows = with_copy(db, tmp, |f| unsafe { rows(f, sql, 8, -1) }).flatten().unwrap_or_default();
    rows.into_iter()
        .map(|r| {
            let text = |i: usize| String::from_utf8_lossy(&r[i]).into_owned();
            Cookie {
                host: text(0),
                name: text(1),
                value: text(2),
                path: text(3),
                expires: firefox_time(text(4).parse().unwrap_or(0.0)),
                secure: text(5) != "0",
                http_only: text(6) != "0",
                same_site: same_site(text(7).parse().unwrap_or(-1)),
            }
        })
        .filter(|c| !c.value.is_empty())
        .collect()
}

/// The value without the SHA-256 of its domain, which Chromium 130 and later put in front before encrypting. Empty when
/// the rest is not text, because a broken value would only sign the user out.
fn own_value(plain: Vec<u8>, host: &[u8]) -> String {
    let own = plain.strip_prefix(&crate::google::sha256(host)[..]).unwrap_or(&plain);
    std::str::from_utf8(own).unwrap_or_default().into()
}

/// Seconds since the Unix epoch. Newer versions of Firefox count milliseconds.
fn firefox_time(n: f64) -> f64 {
    if n > 1e11 { n / 1000.0 } else { n }
}

/// Map a browser's SameSite number to the web engine's: both use 0 none, 1 lax, 2 strict, and an unspecified value
/// (-1) becomes lax, the modern default.
fn same_site(n: i64) -> i32 {
    match n {
        0 => 0,
        2 => 2,
        _ => 1,
    }
}

/// Decrypt one Chromium cookie value. `v10`/`v11` are AES-256-GCM; anything else is an older DPAPI blob.
fn decrypt_value(blob: &[u8], key: &[u8; 32]) -> Vec<u8> {
    if blob.len() > 3 && (&blob[..3] == b"v10" || &blob[..3] == b"v11") {
        // 3-byte tag, 12-byte nonce, then the ciphertext ending in a 16-byte authentication tag.
        if blob.len() < 3 + 12 + 16 {
            return Vec::new();
        }
        let nonce = &blob[3..15];
        let rest = &blob[15..];
        let (cipher, tag) = rest.split_at(rest.len() - 16);
        unsafe { aes_gcm(key, nonce, cipher, tag) }.unwrap_or_default()
    } else if blob.len() > 3 && &blob[..3] == b"v20" {
        Vec::new() // browser-bound (Chrome 127+), out of reach
    } else {
        unsafe { dpapi(blob) }.unwrap_or_default()
    }
}

/// Unprotect a DPAPI blob for the current account.
unsafe fn dpapi(blob: &[u8]) -> Option<Vec<u8>> {
    let mut input = CRYPT_INTEGER_BLOB { cbData: blob.len() as u32, pbData: blob.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(&mut input, None, None, None, None, 0, &mut out).ok()?;
        if out.pbData.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData as *mut _)));
        Some(bytes)
    }
}

/// AES-256-GCM decrypt, using the algorithm provider Windows already ships. None when the tag does not match.
unsafe fn aes_gcm(key: &[u8], nonce: &[u8], cipher: &[u8], tag: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let mut alg = BCRYPT_ALG_HANDLE::default();
        if BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_AES_ALGORITHM, PCWSTR::null(), BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)).is_err() {
            return None;
        }
        let close_alg = Guard(|| { let _ = BCryptCloseAlgorithmProvider(alg, 0); });
        let mode: Vec<u16> = "ChainingModeGCM\0".encode_utf16().collect();
        let mode_bytes = std::slice::from_raw_parts(mode.as_ptr() as *const u8, mode.len() * 2);
        if BCryptSetProperty(alg.into(), BCRYPT_CHAINING_MODE, mode_bytes, 0).is_err() {
            return None;
        }
        let mut hkey = BCRYPT_KEY_HANDLE::default();
        if BCryptGenerateSymmetricKey(alg, &mut hkey, None, key, 0).is_err() {
            return None;
        }
        let destroy_key = Guard(|| { let _ = BCryptDestroyKey(hkey); });
        let (mut nonce, mut tag) = (nonce.to_vec(), tag.to_vec());
        let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: 1,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: nonce.len() as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: tag.len() as u32,
            ..Default::default()
        };
        let mut out = vec![0u8; cipher.len()];
        let mut written = 0u32;
        let r = BCryptDecrypt(hkey, Some(cipher), Some(&mut info as *mut _ as *const _), None, Some(&mut out), &mut written, BCRYPT_FLAGS(0));
        drop(destroy_key);
        drop(close_alg);
        if r.is_ok() {
            out.truncate(written as usize);
            Some(out)
        } else {
            None
        }
    }
}

/// Runs the closure when dropped, so a crypto handle is always released.
struct Guard<F: FnMut()>(F);
impl<F: FnMut()> Drop for Guard<F> {
    fn drop(&mut self) {
        (self.0)()
    }
}

/// Standard base64 decode. None on any character that does not belong.
fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    };
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        if c == b'=' {
            break;
        }
        acc = (acc << 6) | val(c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Run `f` on a copy of a database, which the browser keeps locked while it is open, then delete the copy.
fn with_copy<T>(file: &Path, tmp: &Path, f: impl FnOnce(&Path) -> T) -> Option<T> {
    let side = |p: &Path, end: &str| {
        let mut n = p.as_os_str().to_owned();
        n.push(end);
        PathBuf::from(n)
    };
    let clean = || ["", "-wal", "-shm", "-journal"].iter().for_each(|e| drop(std::fs::remove_file(side(tmp, e))));
    clean();
    let out = std::fs::copy(file, tmp).ok().map(|_| {
        let _ = std::fs::copy(side(file, "-wal"), side(tmp, "-wal"));
        f(tmp)
    });
    clean();
    out
}

/// Read every row of `sql` from an SQLite file with the copy of SQLite that Windows ships. Each column comes back as
/// bytes: `blob_col` is read as a raw blob (for the encrypted value), the rest as text. None on any error, such as a
/// file still locked.
unsafe fn rows(file: &Path, sql: &str, n: i32, blob_col: i32) -> Option<Vec<Vec<Vec<u8>>>> {
    use std::ffi::{c_char, c_int, c_void, CString};
    use windows::core::s;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows::core::w;
    type Db = *mut c_void;
    unsafe {
        let lib = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        macro_rules! get {
            ($name:literal, $t:ty) => {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(GetProcAddress(lib, s!($name))?)
            };
        }
        let open = get!("sqlite3_open_v2", unsafe extern "system" fn(*const c_char, *mut Db, c_int, *const c_char) -> c_int);
        let close = get!("sqlite3_close", unsafe extern "system" fn(Db) -> c_int);
        let prepare = get!("sqlite3_prepare_v2", unsafe extern "system" fn(Db, *const c_char, c_int, *mut Db, *mut *const c_char) -> c_int);
        let step = get!("sqlite3_step", unsafe extern "system" fn(Db) -> c_int);
        let done = get!("sqlite3_finalize", unsafe extern "system" fn(Db) -> c_int);
        let text = get!("sqlite3_column_text", unsafe extern "system" fn(Db, c_int) -> *const u8);
        let blob = get!("sqlite3_column_blob", unsafe extern "system" fn(Db, c_int) -> *const u8);
        let size = get!("sqlite3_column_bytes", unsafe extern "system" fn(Db, c_int) -> c_int);

        let path = CString::new(file.to_str()?).ok()?;
        let sql = CString::new(sql).ok()?;
        let (mut db, mut q): (Db, Db) = (std::ptr::null_mut(), std::ptr::null_mut());
        let mut out = None;
        if open(path.as_ptr(), &mut db, 1 /* read-only */, std::ptr::null()) == 0 && prepare(db, sql.as_ptr(), -1, &mut q, std::ptr::null_mut()) == 0 {
            let col = |i: i32| {
                let p = if i == blob_col { blob(q, i) } else { text(q, i) };
                if p.is_null() {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts(p, size(q, i).max(0) as usize).to_vec()
                }
            };
            let mut v = vec![];
            let end = loop {
                match step(q) {
                    100 => v.push((0..n).map(col).collect()),
                    r => break r,
                }
            };
            out = (end == 101).then_some(v);
            done(q);
        }
        close(db);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Security::Cryptography::{BCryptEncrypt, CryptProtectData};

    // AES-256-GCM encrypt, to build a value the import must read back.
    unsafe fn seal(key: &[u8], nonce: &[u8], plain: &[u8]) -> Vec<u8> {
        unsafe {
            let mut alg = BCRYPT_ALG_HANDLE::default();
            BCryptOpenAlgorithmProvider(&mut alg, BCRYPT_AES_ALGORITHM, PCWSTR::null(), BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0)).unwrap();
            let mode: Vec<u16> = "ChainingModeGCM\0".encode_utf16().collect();
            let mode_bytes = std::slice::from_raw_parts(mode.as_ptr() as *const u8, mode.len() * 2);
            BCryptSetProperty(alg.into(), BCRYPT_CHAINING_MODE, mode_bytes, 0).unwrap();
            let mut hkey = BCRYPT_KEY_HANDLE::default();
            BCryptGenerateSymmetricKey(alg, &mut hkey, None, key, 0).unwrap();
            let (mut nonce, mut tag) = (nonce.to_vec(), vec![0u8; 16]);
            let mut info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
                cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
                dwInfoVersion: 1,
                pbNonce: nonce.as_mut_ptr(),
                cbNonce: nonce.len() as u32,
                pbTag: tag.as_mut_ptr(),
                cbTag: tag.len() as u32,
                ..Default::default()
            };
            let mut out = vec![0u8; plain.len()];
            let mut written = 0u32;
            BCryptEncrypt(hkey, Some(plain), Some(&mut info as *mut _ as *const _), None, Some(&mut out), &mut written, BCRYPT_FLAGS(0)).unwrap();
            let _ = BCryptDestroyKey(hkey);
            let _ = BCryptCloseAlgorithmProvider(alg, 0);
            out.truncate(written as usize);
            let mut v = b"v10".to_vec();
            v.extend_from_slice(nonce.as_slice());
            v.extend_from_slice(&out);
            v.extend_from_slice(&tag);
            v
        }
    }

    unsafe fn protect(data: &[u8]) -> Vec<u8> {
        unsafe {
            let mut input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
            let mut out = CRYPT_INTEGER_BLOB::default();
            CryptProtectData(&mut input, None, None, None, None, 0, &mut out).unwrap();
            let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(out.pbData as *mut _)));
            v
        }
    }

    #[test]
    fn base64_round() {
        assert_eq!(base64_decode("aGVsbG8="), Some(b"hello".to_vec()));
        assert_eq!(base64_decode("TQ=="), Some(b"M".to_vec()));
        assert_eq!(base64_decode("!!"), None);
    }

    #[test]
    fn domain_hash_is_removed() {
        let mut new = crate::google::sha256(b".example.com").to_vec();
        new.extend_from_slice(b"abc123");
        assert_eq!(own_value(new.clone(), b".example.com"), "abc123");
        assert_eq!(own_value(b"abc123".to_vec(), b".example.com"), "abc123");
        // Made for another site: the hash stays in front and is not text.
        assert_eq!(own_value(new, b"other.com"), "");
        assert_eq!(firefox_time(1893456000.0), firefox_time(1893456000000.0));
    }

    #[test]
    fn same_site_numbers() {
        assert_eq!(same_site(-1), 1);
        assert_eq!(same_site(0), 0);
        assert_eq!(same_site(1), 1);
        assert_eq!(same_site(2), 2);
    }

    // Decrypting a value is the same account round-trip the real import does, so it runs on this machine and in CI.
    #[test]
    fn chromium_value_round_trip() {
        let key = [7u8; 32];
        let nonce = [3u8; 12];
        let blob = unsafe { seal(&key, &nonce, b"secret-session-token") };
        assert_eq!(decrypt_value(&blob, &key), b"secret-session-token");
        // A different key must not read it.
        assert!(decrypt_value(&blob, &[9u8; 32]).is_empty());
        // The older format: the whole value is a DPAPI blob.
        let old = unsafe { protect(b"legacy-value") };
        assert_eq!(decrypt_value(&old, &key), b"legacy-value");
    }

    fn base64_encode(data: &[u8]) -> String {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in data.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            s.push(T[(n >> 18 & 63) as usize] as char);
            s.push(T[(n >> 12 & 63) as usize] as char);
            s.push(if c.len() > 1 { T[(n >> 6 & 63) as usize] as char } else { '=' });
            s.push(if c.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
        }
        s
    }

    // Create an SQLite file, run `create`, then insert one row binding `vals` (the index in `blob_cols` is bound as a
    // blob, the rest as text). Enough to stand in for a real cookie database.
    unsafe fn make_db(file: &Path, create: &str, insert: &str, vals: &[&[u8]], blob_cols: &[usize]) {
        use std::ffi::{c_char, c_int, c_void, CString};
        use windows::core::s;
        use windows::core::w;
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
        type Db = *mut c_void;
        unsafe {
            let lib = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).unwrap();
            macro_rules! get {
                ($name:literal, $t:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $t>(GetProcAddress(lib, s!($name)).unwrap())
                };
            }
            let open = get!("sqlite3_open_v2", unsafe extern "system" fn(*const c_char, *mut Db, c_int, *const c_char) -> c_int);
            let exec = get!("sqlite3_exec", unsafe extern "system" fn(Db, *const c_char, *const c_void, *const c_void, *mut *const c_char) -> c_int);
            let prepare = get!("sqlite3_prepare_v2", unsafe extern "system" fn(Db, *const c_char, c_int, *mut Db, *mut *const c_char) -> c_int);
            let bind_text = get!("sqlite3_bind_text", unsafe extern "system" fn(Db, c_int, *const u8, c_int, isize) -> c_int);
            let bind_blob = get!("sqlite3_bind_blob", unsafe extern "system" fn(Db, c_int, *const u8, c_int, isize) -> c_int);
            let step = get!("sqlite3_step", unsafe extern "system" fn(Db) -> c_int);
            let done = get!("sqlite3_finalize", unsafe extern "system" fn(Db) -> c_int);
            let close = get!("sqlite3_close", unsafe extern "system" fn(Db) -> c_int);
            let path = CString::new(file.to_str().unwrap()).unwrap();
            let mut db: Db = std::ptr::null_mut();
            assert_eq!(open(path.as_ptr(), &mut db, 6 /* readwrite|create */, std::ptr::null()), 0);
            let create = CString::new(create).unwrap();
            assert_eq!(exec(db, create.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null_mut()), 0);
            let insert = CString::new(insert).unwrap();
            let mut q: Db = std::ptr::null_mut();
            assert_eq!(prepare(db, insert.as_ptr(), -1, &mut q, std::ptr::null_mut()), 0);
            for (i, v) in vals.iter().enumerate() {
                let col = i as c_int + 1;
                // -1 means SQLite copies the value.
                if blob_cols.contains(&i) {
                    bind_blob(q, col, v.as_ptr(), v.len() as c_int, -1);
                } else {
                    bind_text(q, col, v.as_ptr(), v.len() as c_int, -1);
                }
            }
            assert_eq!(step(q), 101);
            done(q);
            close(db);
        }
    }

    // Build a Chromium profile and a Firefox profile on disk, then read both back through the real entry point.
    #[test]
    fn fixture_round_trip() {
        let base = std::env::temp_dir().join(format!("kiosy-cookie-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let tmp = base.join("tmp");

        // Chromium: User Data / Default, with the key in Local State and one v10 cookie.
        let key = [5u8; 32];
        let wrapped = unsafe { protect(&key) };
        let mut keyed = b"DPAPI".to_vec();
        keyed.extend_from_slice(&wrapped);
        let ud = base.join("ud");
        let prof = ud.join("Default");
        std::fs::create_dir_all(prof.join("Network")).unwrap();
        std::fs::write(ud.join("Local State"), format!(r#"{{"os_crypt":{{"encrypted_key":"{}"}}}}"#, base64_encode(&keyed))).unwrap();
        let mut plain = crate::google::sha256(b".example.com").to_vec();
        plain.extend_from_slice(b"abc123");
        let sealed = unsafe { seal(&key, &[1u8; 12], &plain) };
        unsafe {
            make_db(
                &prof.join("Network").join("Cookies"),
                "CREATE TABLE cookies(host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT, expires_utc INTEGER, is_secure INTEGER, is_httponly INTEGER, samesite INTEGER)",
                "INSERT INTO cookies VALUES (?,?,?,?,?,?,?,?,?)",
                &[b".example.com", b"sid", b"", &sealed, b"/", b"13350000000000000", b"1", b"1", b"1"],
                &[3],
            );
        }
        let got = from_profile(&prof, &tmp);
        assert_eq!(got.len(), 1, "one chromium cookie");
        let c = &got[0];
        assert_eq!((c.host.as_str(), c.name.as_str(), c.value.as_str(), c.path.as_str()), (".example.com", "sid", "abc123", "/"));
        assert!(c.secure && c.http_only && c.same_site == 1 && c.expires > 0.0);

        // Firefox: cookies.sqlite with a plaintext value.
        let ff = base.join("ff");
        std::fs::create_dir_all(&ff).unwrap();
        unsafe {
            make_db(
                &ff.join("cookies.sqlite"),
                "CREATE TABLE moz_cookies(host TEXT, name TEXT, value TEXT, path TEXT, expiry INTEGER, isSecure INTEGER, isHttpOnly INTEGER, sameSite INTEGER)",
                "INSERT INTO moz_cookies VALUES (?,?,?,?,?,?,?,?)",
                &[b"example.org", b"tok", b"plainvalue", b"/", b"1893456000", b"0", b"1", b"2"],
                &[],
            );
        }
        let got = from_profile(&ff, &tmp);
        assert_eq!(got.len(), 1, "one firefox cookie");
        let c = &got[0];
        assert_eq!((c.host.as_str(), c.name.as_str(), c.value.as_str()), ("example.org", "tok", "plainvalue"));
        assert!(!c.secure && c.http_only && c.same_site == 2);

        let _ = std::fs::remove_dir_all(&base);
    }
}
