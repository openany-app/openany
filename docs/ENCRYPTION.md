# How the encryption works

This page explains which keys protect your content, what the server behind
openany.de can still see, and where the limits are. It describes the app in
this repository; paths point to the code. The code comments are in German.

**In short**

- Without an account, none of your content goes to openany.de. The app only
  asks for new versions: on Android at openany.de, on computers at GitHub.
- With an account, content is encrypted on your device before it is uploaded.
  The keys are created on your devices, and the server never gets them.
- The server stores encrypted content plus what syncing needs, such as sizes
  and times. [The full list](#what-the-server-can-see) is below.
- Openany uses established building blocks, but **has not been audited
  independently**. See [Known limits](#known-limits).

## Building blocks

| Purpose | Method |
|---|---|
| Encrypting content and keys | [age](https://age-encryption.org) with X25519 |
| Signatures | Ed25519 |
| Adding a device with six digits | SPAKE2, with HKDF and HMAC-SHA256 |
| Connections between devices nearby | TLS, with a certificate each device creates itself |
| Backup file | age with a passphrase (scrypt) |
| Secrets stored on the device | AES-256-GCM, key in the system's keystore |
| Matrix | the encryption of [matrix-rust-sdk](https://github.com/matrix-org/matrix-rust-sdk) |
| Email, if you switch it on | OpenPGP |

## The keys

| Key | Belongs to | What it does |
|---|---|---|
| **Device keys** | one device | An age key to receive the account key, and an Ed25519 key that signs everything the device sends |
| **Account key** | all your devices | Encrypts your notes, calendars, contacts, messages and the headers of your files |
| **Account seal** | all your devices | Signs your devices and your account key, so the server cannot add a device or swap a key |
| **Hub key** | the members of a hub | Encrypts chat, board and name of the hub |
| **Share key** | one shared folder, album or calendar | Encrypts what is inside, for you and the hubs it is shared with |
| **File key** | one file | Encrypts the content of that file |

Keys travel in sealed "boxes": the account key is encrypted for one particular
device, a hub key for the account key of one member. The server passes the
boxes on but cannot open them. Every box is signed by the device that made it.

Code: [`openany-direktpost`](../app/crates/openany-direktpost/src/lib.rs)
(encryption and signatures),
[`openany-konto`](../app/crates/openany-konto/src/lib.rs) (account and seal),
[`hubschluessel.rs`](../app/crates/openany-hub/src/hubschluessel.rs) (hub key),
[`freigaben.rs`](../app/crates/openany-hub/src/freigaben.rs) (share key)

## What is encrypted

- **Notes:** title, folder and text together. Folder names leave the device
  only in encrypted form.
- **Files, photos, documents:** the content with its own key. Name, type,
  capture date, location and the file key are in an encrypted header.
- **Calendars and contacts:** everything in them, including the address of a
  calendar you subscribe to.
- **Direct messages:** text and attachments, for the account key of the
  recipient and your own.
- **Hubs:** name, chat, board and everything shared in them.

So that the server can tell whether two devices have the same version, it gets
a fingerprint of some items. A secret from your account key goes into it, so
the server can compare fingerprints but not guess the content behind them.

Code: [`notizschloss.rs`](../app/src-tauri/src/notizen/notizschloss.rs),
[`dateischloss.rs` (headers)](../app/src-tauri/src/dateien/dateischloss.rs),
[`dateischloss.rs` (contents)](../app/crates/openany-direktpost/src/dateischloss.rs)

## Adding a device

The new device shows six digits, and you type them in on a device you already
use. Both run SPAKE2 with these digits as the password. The digits are never
sent. Someone in between, the server included, has one guess in a million per
attempt, and a wrong guess ends it. After three failures within an hour, your
device accepts no further requests for a while.

Afterwards your existing device knows the real keys of the new one, signs them
with the account seal and packs the account key for it. The new device learns
the account seal in the same step, from your device and not from the server.

Code: [`freischalten.rs`](../app/crates/openany-direktpost/src/freischalten.rs)
(over the internet),
[`koppeln.rs`](../app/crates/openany-nahbereich/src/koppeln.rs) (nearby)

## Removing a device

A revoked device loses its access to the server, and the account key gets a
new version that only the remaining devices receive. What the device had
already downloaded stays on it. The older versions of the key are kept so that
your existing content remains readable.

## Other people

Your device remembers the account seal of another account the first time it
sees it. From then on it does not accept a different one from the server
without asking you.

The first time, it has to rely on the server. To rule out that somebody sits
in between, compare the **safety number**: twelve groups of digits that must
be the same on both devices. If it changes later, the app warns you and holds
messages to that person back until you have looked at it.

## Hubs

The members of a hub are kept in a chain of signed entries: founding, joining,
role, leaving. Every device checks the chain itself. The server stores it but
cannot add anybody to it, and keys are packed only for accounts in the list.

When somebody leaves, the hub key and the affected share keys change. The
person keeps what they already received but cannot read anything new. A new
member can read the earlier chat.

Code: [`mitglieder.rs`](../app/crates/openany-nahbereich/src/mitglieder.rs),
[`serverkette.rs`](../app/crates/openany-hub/src/serverkette.rs)

## Nearby, without a server

Devices in the same network talk to each other directly over TLS. Each one has
created its own certificate and is recognised by its fingerprint. If the
fingerprint is not the expected one, the connection fails before anything is
sent. Your own devices are paired with six digits as described above; when you
invite someone to a hub, both screens show the same six digits to compare.

Code: [`tls.rs`](../app/crates/openany-nahbereich/src/tls.rs),
[`einladen.rs`](../app/crates/openany-nahbereich/src/einladen.rs)

## On the device

Keys, access tokens and mailbox passwords are locked with AES-256-GCM. The key
to them is in the Android Keystore, the macOS Keychain, the Windows Credential
Manager or the Secret Service on Linux. A Linux system without a Secret
Service has no safe place for it; the secrets are then plain files that only
your user account can read, and the app says so.

**Your content itself is not encrypted a second time on the device.** Notes,
files and the database are protected by the screen lock and the device
encryption of your system. On a computer, switch on FileVault, BitLocker or
LUKS.

Code: [`tresor.rs`](../app/src-tauri/src/konto/tresor.rs)

## Backup file

The backup is an ordinary age file with a tar archive inside. The app suggests
a passphrase of six random words (about 77 bits). You can open the file
without Openany: `age -d backup.age | tar x`. It contains your keys and
passwords too, so keep the file and the passphrase apart.

Code: [`openany-sicherung`](../app/crates/openany-sicherung/src/lib.rs)

## Matrix and email

- **Matrix:** the app talks directly to your Matrix server. The encryption is
  the one built into Matrix.
- **Email:** the app talks directly to your mail provider over TLS. Without
  OpenPGP the provider can read your emails, as with any mail program. With
  OpenPGP the text is encrypted, while sender, recipient and time stay visible.

openany.de does not see any of it, with one exception: if you want instant
notifications for Matrix, your Matrix server sends a wake-up signal through
openany.de. It names the room and the event, but contains no text.

## What the server can see

With an account, openany.de and its sign-in service know:

- your user name; an email address is not asked for and not stored
- your devices with the names you gave them, their public keys and when they
  were last used
- for each item: its kind (such as note, event, file or folder), its size and
  times, which device last changed it, the calendar an event is in, and the
  share an item belongs to, but not how your folders are named or nested
- who writes direct messages to whom, when, how large they are, and when they
  were read
- your hubs with members and roles, but not their names
- settings such as language, time zone and design, and your storage use
- notices the server writes itself, such as "new device signed in"

IP addresses are not stored. To slow down password guessing, a checksum of the
address is kept in memory for a few minutes. Wake-up signals for notifications
carry no text and do not go through Google. The complete text is in the
[privacy policy](https://openany.de/en/datenschutz).

## Known limits

- **No independent audit.** Neither Openany nor the SPAKE2 library it uses
  has been audited by a third party.
- **No forward secrecy for synced content and direct messages.** They are
  encrypted with long-lived keys so that all your devices can read the whole
  history. Whoever obtains your account key and the stored data can read older
  content. Matrix chats use Matrix's own method.
- **A dishonest server can leave things out.** It cannot read your
  content or change it unnoticed, but it can withhold or delay changes, and it can claim that one of
  your own items was deleted. Dissolving a hub is signed and cannot be faked.
- **A revoked device keeps the account seal.** On its own that is of no use,
  because its access is blocked. Together with a dishonest server it could
  vouch for another device in your name. If that is a risk for you, start with
  a new account.
- **Sizes are visible.** Encrypted items are not padded to hide their length.
- **The form at openany.de/report runs in the browser.** Its code comes from
  the server each time you open it, so there you trust the server at that
  moment. The app does not have this limit.
- **Downloads are not reproducible yet.** You can read the code, build it
  yourself and check signatures and checksums, but there is no way yet to
  prove that a download was built from exactly this code. Updates of the
  desktop apps are only installed with a valid signature; on Android, the
  system only accepts updates signed with the same certificate.
- **The server code is not public.** The app is built so that it does not have
  to trust the server with your content; the limits of that are listed above.

If you find something that is wrong or missing here, please report it as
described in [SECURITY.md](../SECURITY.md).
