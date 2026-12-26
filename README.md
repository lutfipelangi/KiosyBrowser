
<p align="center"><img src="assets/icon.png" width="112" alt="Madify icon"></p>

<h1 align="center">Madify</h1>

<p align="center"><b>Source code of Madify — a lightweight web browser for Windows 10 and 11, written in Rust.</b></p>

<p align="center">
  <a href="https://github.com/madriztra/Madify/releases/latest"><b>Download</b></a>
  &nbsp;·&nbsp; <a href="https://getmadify.github.io/">Website</a>
  &nbsp;·&nbsp; <a href="https://github.com/madriztra/Madify">Releases &amp; issues</a>
  &nbsp;·&nbsp; <a href="#contributing">Contributing</a>
</p>

Madify is a free, lightweight web browser for Windows. The whole app — window, tabs, menus, settings, home page — is native Rust, about 1.4 MB. Web pages are rendered by Microsoft's WebView2 (Chromium), which Windows 11 already includes, and the web engine only starts when you open a website.

This repository holds the full source. Releases, the download, documentation, and the issue tracker live in the [madriztra/Madify](https://github.com/madriztra/Madify) repository.

## Build

You need [Rust](https://rustup.rs/) with the MSVC toolchain on 64-bit Windows.

```powershell
.\build.ps1 -Test
```

This runs the tests and writes `Madify.exe`, `Madify-Setup.exe`, and `Madify-Portable.zip` to `dist\`. Drop `-Test` to skip the tests. The portable zip also contains this source code, in `Madify\source`, without the screenshots; `build.ps1` works from there too. To build just the browser binary:

```powershell
cargo build --release -p madify
```

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | The browser: window, tabs, UI drawing, settings, home page, extensions |
| `src/engine.rs` | WebView2 integration (the Chromium web engine) |
| `src/crx.rs`, `src/ext.rs` | Chrome Web Store extensions (CRX3 download and management) |
| `src/passwords.rs` | Import of passwords from a CSV file into the profile's own encrypted store |
| `src/translate.rs` | Page translator and quick translate, contributed by [PhamTriHien](https://github.com/PhamTriHien) |
| `src/google.rs`, `src/sync.rs` | Optional Google sign-in (OAuth) and sync |
| `setup/` | The installer and uninstaller (one self-drawn exe) |
| `assets/` | Icon, logo, and `lang.txt` (the six-language string table) |
| `store/` | Microsoft Store packaging |
| `build.ps1` | Builds the browser, the installer, and the portable zip into `dist\` |

Interface strings are keyed in Indonesian in the code and translated in `assets/lang.txt` as `id|en|es|zh|ar|vi`. The tests check that every key is present in all six languages.

## Contributing

Contributions are welcome — bug fixes, features, translations, and documentation.

1. Open an [issue](https://github.com/madriztra/Madify/issues) first for anything larger than a small fix, so we can agree on the approach.
2. Fork, create a branch, and make your change. Keep it focused.
3. Run `.\build.ps1 -Test` and make sure the tests pass.
4. Open a pull request describing what changed and why.

Please keep the code style consistent with what is already there. Contributors agree to the [Contributor License Agreement](CLA.md) with a comment in their first pull request.

## Google sign-in (optional)

Google sign-in needs a `google.json` OAuth client file from Google Cloud. It is read at build time (and at runtime from beside `Madify.exe` or the data folder) and is intentionally **git-ignored** — it is never committed. The browser builds and runs fine without it; Google sign-in is simply disabled.

## License

[MIT](LICENSE) © 2026 madriztra. The [CLA](CLA.md) applies to contributors only.

Madify renders pages with Microsoft WebView2, which is made by Microsoft and governed by Microsoft's own terms.





&#x20;\<p align="center">   \<img src="assets/icon.png" width="112" alt="Kiosy Browser icon"> \</p>

\<h1 align="center">Kiosy Browser\</h1>

\<p align="center">   \<b>A lightweight web browser for Windows 10 and 11, written in Rust.\</b> \</p>

\<p align="center">   \<a href="[https://browser.kiosy.my.id/](https://browser.kiosy.my.id/)">\<b>Website & Download\</b>\</a>   \&nbsp;·\&nbsp;   \<a href="[https://browser.kiosy.my.id/](https://browser.kiosy.my.id/)">Documentation\</a>   \&nbsp;·\&nbsp;   \<a href="#contributing">Contributing\</a> \</p>

Kiosy Browser is a free, lightweight web browser for Windows. The application interface — including the window, tabs, menus, settings, and home page — is built natively with Rust.

Web pages are rendered using Microsoft's WebView2 (Chromium-based engine), which is included with modern Windows installations. The web engine starts when you open a website.

This repository contains the source code of Kiosy Browser. Visit the official website for downloads, documentation, and product information:

[**https://browser.kiosy.my.id/**](https://browser.kiosy.my.id/)

## Build

You need [Rust](https://rustup.rs/) with the MSVC toolchain on 64-bit Windows.

Run the build script:

```powershell
.\build.ps1 -Test
```

This runs the project's tests and builds the application using the repository's build configuration.

To build the release version directly:

```powershell
cargo build --release
```

Make sure the required Windows build tools and WebView2 dependencies are available.

## Project layout

| Path                           | What it is                                                                         |
| ------------------------------ | ---------------------------------------------------------------------------------- |
| `src/`                         | Browser application: window, tabs, UI drawing, settings, home page, and extensions |
| `src/engine.rs`                | WebView2 integration (Chromium web engine)                                         |
| `src/crx.rs`, `src/ext.rs`     | Chrome extension support (CRX3 download and management)                            |
| `src/passwords.rs`             | Password import and encrypted profile storage                                      |
| `src/translate.rs`             | Page translator and quick translation                                              |
| `src/google.rs`, `src/sync.rs` | Optional Google sign-in (OAuth) and synchronization                                |
| `setup/`                       | Installer and uninstaller                                                          |
| `assets/`                      | Application icons, logos, and language resources                                   |
| `store/`                       | Microsoft Store packaging                                                          |
| `build.ps1`                    | Build script                                                                       |

## Contributing

Contributions are welcome — bug fixes, features, translations, and documentation.

1. Open an issue before starting larger changes so the proposed approach can be discussed.
2. Fork the repository and create a separate branch.
3. Keep changes focused and consistent with the existing code style.
4. Run the available tests and make sure they pass.
5. Submit a pull request describing what changed and why.

## Google sign-in (optional)

Google sign-in requires a `google.json` OAuth client configuration file from Google Cloud.

The file is read during the build and at runtime from the application directory or data folder. It should remain private and must never be committed to the repository.

Kiosy Browser can still be built and used without this file. Google sign-in will simply be unavailable.

## License

See the [LICENSE](LICENSE) file for licensing information.

Kiosy Browser uses Microsoft WebView2 to render web pages. WebView2 is developed by Microsoft and is subject to Microsoft's own terms and licenses.

---

\<p align="center">
&#x20; \<b>Kiosy Browser\</b>\<br>
&#x20; Lightweight. Fast. Built for Windows.
&#x20; \<br>
&#x20; \<a href="[https://browser.kiosy.my.id/](https://browser.kiosy.my.id/)">browser.kiosy.my.id\</a>
\</p>

