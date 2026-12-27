# Security

## Reporting a vulnerability

Please report vulnerabilities **privately**, not as a public issue:

- on GitHub: [Report a vulnerability](https://github.com/openany-app/openany/security/advisories/new)
- without a GitHub account: through the form at
  [openany.de/report](https://openany.de/report) under "Question or request".
  It is encrypted in your browser, and you can read the reply there with your
  code.

Helpful details: the platform and version (at the end of the help in the
app), what an attacker needs, what they gain, and the steps to reproduce it.
English and German are both fine.

Please allow time for a fix before publishing details. If you would like to be
named in the release notes, say so in your report. There is no bug bounty.

## What is covered

- the apps for Android, Windows, macOS and Linux in this repository
- the server behind openany.de, including the sign-in service

Please test only with your own accounts and devices, and do not run load tests
against openany.de.

## Supported versions

Only the latest release of each platform receives fixes. The desktop apps
update themselves; on Android, install the new APK over the old one.

## How it is protected

[docs/ENCRYPTION.md](docs/ENCRYPTION.md) describes the keys, what the server
can still see, and the known limits.
