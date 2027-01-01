# Security

Please do not open an issue for a security problem. Use [Report a vulnerability](https://github.com/hajizadaravan/zehin/security/advisories/new) instead: only you and I can read it until there is a fix.

Say what an attacker could do, how to make it happen, and which version you have. The version is in Settings, under About.

There is no release yet, so fixes go into the latest code and nowhere else.

## What counts

Zehin opens no network connection of its own. It reads and writes files in a folder that other programs, and sometimes other people, can change too. So these matter most:

- a note, a file name or a link inside the folder that makes Zehin read, change or delete something outside it;
- a note that runs a command or a program;
- unsaved text or earlier versions that another user of the same computer can read.

Lost text and crashes are bugs. [Open an issue](https://github.com/hajizadaravan/zehin/issues/new/choose) for those, unless somebody could cause them on purpose with a file they send you.
