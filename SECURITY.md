# Security Policy

## Reporting a vulnerability

Open a private security advisory on the repo's GitHub "Security" tab, or contact the maintainer directly. Do not open a public issue for a security report.

## Scope note: `install.sh`

`install.sh` downloads the release installer and runs `radin install`. That installs the companion tools (rtk, caveman, codebase-memory-mcp and others) with the package manager you pick, and asks every question before its first write. Found a path where it writes before your answers, or runs a package manager you have not already run? That is a security bug. Report it as above.
