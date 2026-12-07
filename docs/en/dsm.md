# On a Synology NAS

[Deutsch](../de/dsm.md)

Smart NAS Depot comes as a package for DSM 7, with an app of its own. Nothing has to be
typed: packages, sharing and who may get them are all chosen in the app.

## Installing

1. Download `nasdepot_<version>_dsm7_x86_64.spk` for Intel and AMD models, or
   `nasdepot_<version>_dsm7_aarch64.spk` for ARM models with 64 bits, from the
   [releases](https://github.com/SoulInfernoDE/synology-nas-depot/releases).
2. In Package Center, choose **Manual Install** and the file. DSM warns that the package
   is not from Synology; it is not signed by Synology, as no package of other publishers is.
3. Open **Smart NAS Depot** in the main menu.

DSM creates a shared folder **SPK**. What is put there with File Station is offered as
well. The settings and the data folder are in the package's own folder, which DSM keeps
when the package is updated or installed again.

## The app

- **Start** says in one sentence whether everything works, how many packages are offered
  and how many wait, and suggests the next steps.
- **Packages:** drop `.spk` files or choose them. Each one is checked first; what does not
  pass is not offered, and the app says why. Uploads from a CI wait here until they are
  released or rejected. Every version can be moved to another channel or withdrawn.
- **Share:** groups get packages nobody else sees. Every device gets an address of its
  own, shown once, which can be taken back.
- **Who may get them:** only this NAS, the home network, or the internet through DSM's
  reverse proxy with HTTPS. The app writes the settings, checks them first, and the
  package source starts again with them.
- **For developers:** uploads from a CI with tokens, and the log.

The app follows the language of DSM, English or German, and the light or dark mode of the
system; both can be switched in the app.

## Package Center on the same NAS

**Connect** on the start page adds `http://127.0.0.1:8086/` as a package source of
Package Center. The packages appear under **Community** and are updated like others.

## Who may get packages

| Choice | Listens on | Address for other devices |
|---|---|---|
| Only this NAS | `127.0.0.1` | none |
| Home network | all addresses, only private networks admitted | `http://<the NAS>:8086/` |
| Internet | `127.0.0.1`, behind DSM's reverse proxy | `https://<your name>/` |

For the internet, a name has to point at your connection and port 443 has to be
forwarded to the NAS. The app can create the rule of the reverse proxy.

## Safeguards on DSM

DSM 7.2 runs on Linux 4.4 or 5.10. These kernels offer neither Landlock nor the system
call filter (seccomp) that Smart NAS Depot uses elsewhere. On DSM it is protected by
running every role as a process of its own and as a user of its own without rights, and
by answering only this NAS until you choose otherwise. The app shows which safeguards
are missing.

## Limits

- Tried on Virtual DSM 7.4.1 (x86_64). Real models and ARM have not been tried yet.
- Only administrators of DSM can use the app.
- The settings file `nasdepot.toml` is written by the app; changes made by hand are
  replaced the next time the app saves.
