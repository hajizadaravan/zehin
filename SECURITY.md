# Security

Please do not open an issue for a security problem. Use [Report a vulnerability](https://github.com/hajizadaravan/zehin/security/advisories/new) instead: only you and I can read it until there is a fix.

Say what an attacker could do, how to make it happen, and which version you have. The version is in Settings, under About.

During the alpha, fixes go into the newest release. Keep a separate backup of your notes.

## Updates

Zehin only checks GitHub when you ask or enable automatic updates. It sends no notes, folder names or account data. Like any HTTPS request, the check exposes your IP address to the service.

After a crash, Zehin can send an [error report](docs/using.md#error-reports). It leaves the computer only when you press **Send** or have turned the setting on.

Zehin verifies each in-app update against its [public key](packaging/zehin.pub) before running it. The detached Ed25519 signature covers the exact file name, the version without the leading `v` and the lowercase SHA-256 digest of the file. Each field ends with a single line feed. The Windows installer has a detached signature and does not carry an Authenticode certificate.

## What counts

Zehin reads and writes files in a folder that other programs and other people can change. Please report any of the following.

- an update that can replace the app without a valid signature for its platform and version
- a note, a file name or a link inside the folder that makes Zehin read, change or delete something outside it;
- an error report that leaves without consent, or that has text, names or paths from your computer in it;
- a note that runs a command or a program;
- unsaved text or earlier versions that another user of the same computer can read.

Lost text and crashes are bugs. [Open an issue](https://github.com/hajizadaravan/zehin/issues/new/choose) for those, unless somebody could cause them on purpose with a file they send you.
