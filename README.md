# Openany

**Notes, calendar, files, photos, contacts and messages in one app. On your
devices, end-to-end encrypted, and without an account if you like.**

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="images/hero-dark.webp">
  <img src="images/hero-light.webp" alt="Openany on a computer with an open note, and on a phone with the chat of a hub">
</picture>

- **Yours first.** Your data lives on your devices, and the app works offline.
  There are no ads, no tracking and no Google services.
- **Between all your devices.** Android, Windows, macOS and Linux sync
  directly over the same Wi-Fi, without a server in between.
- **Unreadable for the server.** The optional account at
  [openany.de](https://openany.de) syncs over the internet. Your content is
  encrypted on your device first; the server never holds a key to it.
  [How the encryption works](docs/ENCRYPTION.md)

## Download

Ready to install, no need to compile anything yourself.

| Platform | Download | |
|---|---|---|
| **Android** 7+ (64-bit ARM) | [⬇ APK](../../releases/download/android-v1.2.11/openany-android-1.2.11.apk) | [all files](../../releases/tag/android-v1.2.11) |
| **Windows** 10/11 (64-bit) | [⬇ Installer](../../releases/download/windows-v1.2.11/openany-windows-1.2.11-setup.exe) | [all files](../../releases/tag/windows-v1.2.11) |
| **macOS** 11+ (Intel and Apple silicon) | [⬇ DMG](../../releases/download/macos-v1.2.11/openany-macos-1.2.11-universal.dmg) | [all files](../../releases/tag/macos-v1.2.11) |
| **Linux** (x86-64) | [⬇ AppImage](../../releases/download/linux-v1.2.11/openany-linux-1.2.11-x86_64.AppImage) | [all files](../../releases/tag/linux-v1.2.11) (also `.deb`) |

First start on Windows or macOS: see [Installing](#installing).

## A look inside

| Notes | Calendar | Storage | Hubs |
|:---:|:---:|:---:|:---:|
| <img src="images/notes.webp" width="200" alt="List of notes and folders"> | <img src="images/calendar.webp" width="200" alt="Month view with events from several calendars"> | <img src="images/storage.webp" width="200" alt="Files, media and documents"> | <img src="images/hub.webp" width="200" alt="Chat of a shared hub"> |
| Markdown, links between notes, graph, PDF export | Several calendars, recurring events, subscriptions | Files, photos, audio and scanned documents with text recognition | Share notes, folders and calendars, chat and draw together |

The pictures show sample data in the "Lilac" design.

## Features

<details>
<summary><b>Everything the app can do</b></summary>

**Notes**
- Markdown editor with toolbar and shortcuts, autosave
- Nested folders, full-text search
- Wikilinks with backlinks, nested #tags, graph view and automatic index
- Citations from a CSL-JSON library (e.g. exported from Zotero)
- Images and files inside notes, PDF export
- Print version: a folder as a formal document with outline, bibliography and footnotes – typeset on the device

**Storage**
- Media library for photos, videos and audio with nested albums, capture date and location, camera buttons, and your own album covers
- Record audio right in the app: microphone on Android, Windows and macOS; system audio on Android 10+ and Windows; on Android also with the screen off
- Audio player with waveform – tap to jump to any position
- Files in folders and documents in nested binders
- Photographed documents become searchable PDFs – text recognition runs on the device
- Full-text search in PDFs, Word, OpenDocument, text and Markdown files
- PDF viewer: fill in forms, highlight, draw, add text and comments

**Calendar**
- Multiple calendars with colours, month and week view
- All-day, multi-day and recurring events
- Subscriptions to external ICS calendars

**Hubs – nearby, or end-to-end encrypted through openany.de**
- Nearby without a server: invite members in person; both devices show the same six digits to confirm
- Hub chat; share note folders (read or edit), folders, albums, binders and calendars with the members
- One board per hub ([Excalidraw](https://excalidraw.com)): sketch and arrange together, changes from several people are merged
- Write notes and draw on the board together in real time with members nearby

**Messages**
- Matrix with end-to-end encryption, several accounts
- Email through your own mailbox (IMAP/SMTP) – with OpenPGP encryption and signatures
- Direct messages through openany.de, end-to-end encrypted, with attachments
- Messages to devices nearby, without any server; strangers can only send requests

**Address book**
- Any number of phone numbers, addresses and channels per contact, each with its own label

**Your devices and your data**
- Pair your own devices and sync them directly over Wi-Fi
- Add a new device by typing the six digits it shows on a device you already have – there is no password and nothing the server could reset
- Delete your account yourself, from within the app
- Support requests from the help, encrypted, without an email address
- Encrypted backup file ([age](https://age-encryption.org)) with a six-word passphrase – restore on another device
- Credentials and keys locked in the Android Keystore
- Instant notifications without Google services
- Seven languages (English, German, Spanish, French, Polish, Portuguese, Ukrainian), light and dark mode, several designs

</details>

The full manual is in **[help/README.md](help/README.md)**.

## Installing

- **Android:** open the APK on your device; Android asks once whether
  installs from this source are allowed.
- **Windows:** run the installer. SmartScreen may warn because the app is
  not code-signed yet – choose "More info" → "Run anyway".
- **macOS:** open the DMG and drag Openany to Applications. The app is not
  notarised yet, so macOS blocks the first launch: open **System Settings →
  Privacy & Security** and click **"Open Anyway"** next to the message about
  Openany (on macOS 14 and older, right-click the app and choose "Open").
- **Linux:** make the AppImage executable and start it, or install the
  `.deb` on Debian/Ubuntu.

The desktop apps update themselves. Each platform has its own version
number, so a release is called e.g. "Windows 1.0.0". Every file comes with
its SHA-256 checksum; see [all releases](../../releases).

## Security

- [How the encryption works](docs/ENCRYPTION.md): what is encrypted with
  which key, what the server can still see, and the known limits.
- Found a vulnerability? Please report it privately, see
  [SECURITY.md](SECURITY.md).

## Questions, bugs, ideas

[Issues](../../issues) are welcome, in English or German. Code contributions
cannot be merged here at the moment; [CONTRIBUTING.md](CONTRIBUTING.md)
explains why and what helps instead.

## What's inside

| Folder | Contents |
|---|---|
| `app/` | the app: user interface (Vue) and program (Rust, Tauri 2) |
| `app/crates/` | the building blocks: storage, sync, nearby devices, encryption, email/OpenPGP, backup, sign-in |
| `packages/oberflaeche/` | the user interface components and translations |
| `matrix/core/` | the Matrix core (end-to-end encrypted messages) |
| `docs/` | how the encryption works |
| `help/` | the manual, generated from the app's help texts |

The code and its comments are mostly in German. Development happens in a
non-public repository; this one receives the state of the app with each
release. The server is not part of it.

## Building it yourself

You need Rust (stable), Node.js 22, and for Android the Android SDK with NDK,
Java 21 and the Tauri CLI 2 (`cargo install tauri-cli --version "^2"`).

```bash
cd app
npm ci
cargo test                                   # check the building blocks
cargo tauri android build --apk --target aarch64
```

Without your own signing key the result is an unsigned APK. How signing is
wired in is described in `app/src-tauri/gen/android/app/build.gradle.kts`.

## Licence

Copyright © 2026 openany.de

Openany is **source-available** under the **Elastic License 2.0** (SPDX:
`Elastic-2.0`), see [LICENSE](LICENSE). In short: you may read, use, modify
and redistribute it. You may not offer it to others as a hosted or managed
service, circumvent licence key functionality, or remove licence and
copyright notices. Because of these limits it is not "open source" as the
Open Source Initiative defines it. Only the text in `LICENSE` is binding.

## Contact

info@openany.de
