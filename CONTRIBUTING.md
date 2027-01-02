# Contributing to Kiosy Browser

Thanks for wanting to help. Bug fixes, features, translations, and documentation are all welcome. Kiosy Browser is licensed under the MIT license.

For product information and downloads, visit the official website at [browser.kiosy.my.id](https://browser.kiosy.my.id).

## Before you start

For anything larger than a small fix, open an [issue](https://github.com/lutfipelangi/KiosyBrowser/issues) first so we can agree on the approach before you spend time on it.

## Making a change

1. Fork this repository and create a branch for your change.
2. Build and test on 64-bit Windows with the MSVC Rust toolchain:

   ```powershell
   .\build.ps1 -Test
   ```

   The tests must pass. See the README for build details and the project layout.
3. Keep the change focused, and match the style of the surrounding code.
4. Open a pull request that says what changed and why.

## Translations

Interface text lives in `assets/lang.txt`, one line per string as `id|en|es|zh|ar|vi|ru|pt-BR` (Indonesian, English, Spanish, Chinese, Arabic, Vietnamese, Russian, Brazilian Portuguese). Keep the number of `{}` placeholders the same across all eight columns — the tests check this.

## Security

Please do not open a public issue for a security problem. Use [private vulnerability reporting](https://github.com/lutfipelangi/KiosyBrowser/security/advisories/new) instead.
