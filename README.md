

<p align="center"><img src="assets/icon.png" width="112" alt="Kiosy Browser icon"></p>

<h1 align="center">Kiosy Browser</h1>

<p align="center"><b>Source code of Kiosy Browser — a lightweight web browser for Windows 10 and 11, written in Rust.</b></p>

<p align="center"> <a href="https://github.com/lutfipelangi/KiosyBrowser/releases/latest"><b>Download</b></a>  ·  <a href="https://browser.kiosy.my.id">Website</a>  ·  <a href="https://github.com/lutfipelangi/KiosyBrowser/issues">Issues</a>  ·  <a href="#contributing">Contributing</a> </p>

<p align="center"> <img src="https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D6?style=flat-square&logo=windows" alt="Platform" /> <img src="https://img.shields.io/badge/Built%20with-Rust-000000?style=flat-square&logo=rust" alt="Built with Rust" /> <img src="https://img.shields.io/badge/Engine-WebView2-0078D6?style=flat-square" alt="WebView2" /> <img src="https://img.shields.io/badge/License-MIT-green?style=flat-square" alt="License" /> </p>

Kiosy Browser is a free, lightweight web browser for Windows. The whole app — window, tabs, menus, settings, home page — is native Rust. Web pages are rendered by Microsoft's WebView2 (Chromium), which is included with modern Windows installations, and the web engine only starts when you open a website.

This repository holds the full source code of Kiosy Browser. Visit the official website for downloads and product information:

**[browser.kiosy.my.id](https://browser.kiosy.my.id/)**

## Build

You need [Rust](https://rustup.rs/) with the MSVC toolchain on 64-bit Windows.

```powershell
.\build.ps1 -Test
```

This runs the tests and builds Kiosy Browser using the project's build configuration. Drop `-Test` to skip the tests.

To build just the browser binary:

```powershell
cargo build --release
```

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | The browser: window, tabs, UI drawing, settings, home page, extensions |
| `src/engine.rs` | WebView2 integration (the Chromium web engine) |
| `src/crx.rs`, `src/ext.rs` | Chrome Web Store extensions (CRX3 download and management) |
| `src/passwords.rs` | Import of passwords from a CSV file into the profile's encrypted store |
| `src/translate.rs` | Page translator and quick translate |
| `src/google.rs`, `src/sync.rs` | Optional Google sign-in (OAuth) and sync |
| `setup/` | The installer and uninstaller |
| `assets/` | Icon, logo, and language resources |
| `store/` | Microsoft Store packaging |
| `build.ps1` | Builds the browser and installer |

## Contributing

Contributions are welcome — bug fixes, features, translations, and documentation.

1. Open an issue first for anything larger than a small fix, so we can agree on the approach.
2. Fork, create a branch, and make your change. Keep it focused.
3. Run `.\build.ps1 -Test` and make sure the tests pass.
4. Open a pull request describing what changed and why.

Please keep the code style consistent with what is already there. See the repository's `CLA.md` if a Contributor License Agreement applies.

## Google sign-in (optional)

Google sign-in needs a `google.json` OAuth client file from Google Cloud. It is read at build time and at runtime from beside the application executable or the data folder. The file contains private credentials and must remain **git-ignored** — it must never be committed.

The browser builds and runs without it; Google sign-in is simply disabled.

## License

See [LICENSE](LICENSE) for licensing information.

Kiosy Browser renders pages with Microsoft WebView2, which is made by Microsoft and governed by Microsoft's own terms.

---

<p align="center">
  <b>Kiosy Browser</b><br>
  Lightweight. Fast. Built for Windows.
  <br>
  <a href="https://browser.kiosy.my.id/">browser.kiosy.my.id</a>
</p>







