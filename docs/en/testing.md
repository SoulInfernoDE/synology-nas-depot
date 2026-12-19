# What has been tested

[Deutsch](../de/testing.md)

State of version 0.11.1. Honest about the gaps, so that you can decide whether it
is enough for you.

## Automatic tests

More than 340 tests run on every change, on amd64 and arm64, with Landlock and the system
call filter required: unit tests, a corpus of 67 good and broken
packages, property tests with damaged and random input, tests of the finished
program over TCP, Unix sockets and socket activation, and the MCP server over
plain protocol messages in the current and the previous revision. The strict
reader is compared with a common tar library. For 0.1, 58 protective
measures were removed one by one, for 0.2 another 74. Of those the tests noticed 51
at first; 17 others got tests. For the remaining six, another measure behind them
takes over, or noticing would take a faulty disk.

The storage is tried the hard way: processes are killed while they write, every page
of the database and every byte of a backup file is damaged, the time stamp of a
changed package is reset, and the process that examines packages hangs, fails and
lies.

Uploads are tried with wrong, expired, revoked and foreign tokens, in many and few
pieces, interrupted at several places and by killing the server, with a full drive,
with files that change while they wait, and with messages a server that was taken over
could send. The same happens with the `.deb` on four distributions and with the image.

Private feeds are tried the way somebody would who wants to see more: without a key, with
foreign, revoked and expired ones, from other networks, with links that were cut, changed
or made for another package, through icons, the page for browsers, the folder, remembered
answers, backups and logs.

Taking over releases is tried against a server of our own that behaves well, badly and
like an attacker: wrong certificates, redirects into other networks and to other servers,
endless, broken and wrong answers, forged webhooks, files that change.

Pages are tried with packages full of markup, every link on every page is followed, also
behind a path of a proxy, and private packages are looked for on all of them. Statistics
and metrics are searched for everything they must not contain.

Statements of a CI are forged in every way that is known for them, and every single thing
an identity names is changed. A real attestation is examined with every single character
of its log entry and checkpoint changed, and with parts missing. MCP over the network is
asked by strangers, with foreign tokens, under foreign names and by web pages.

SQLite, PostgreSQL, MariaDB and MySQL pass the same tests, also against somebody who talks
to the database directly. PostgreSQL is tried in versions 15 to 19, MariaDB in 10.11, 11.4,
11.8 and 12.3, MySQL in 8.4 and 9.7: with several at the same time, lost connections,
restarts, connections that fall silent, databases under a wrong name, languages and
character sets that compare differently, accounts that log in for the first time, and
somebody in between who wants to read along. Older versions are refused. A server that
asks for a file, sends more than was asked for or wants a password in plain text without
TLS gets nothing. Moving is interrupted at many points, and goes from one kind of server
to every other.

## Tried by hand

- **The pages** in Firefox and in Chromium, wide and narrow, light and dark, in both
  languages. This uncovered that long descriptions were cut off.
- **Asking real servers for releases:** GitHub and Codeberg (Forgejo), and a server with an
  expired certificate, which was refused. From GitHub, with the program of release 0.5.0, a
  free package was taken over: it is identical to what a browser gets, waits for its
  release and is not fetched again.
- **Package Center of Virtual DSM 7.4.1:** list, icons and filtering by platform,
  excluded platform and DSM version; beta channel; installing, updating and
  installing a beta version, through the interfaces Package Center uses. What was
  learned about DSM on the way is in [Protocol](protocol.md).
- **Channels, private feeds and uploads with Package Center of Virtual DSM 7.4.1,** with
  0.5.0 and 0.5.1: lists, installing and updating through every kind of address, changing
  channels, an upload before and after its release, withdrawing, revoking a key, a key
  for another network, the main feed switched off. This uncovered two mistakes, both
  corrected in 0.5.1: links became invalid with a restart although DSM keeps lists, and
  wrong keys also locked out devices with a good one behind the same address.
- **The DSM package of 0.11 on Virtual DSM 7.4.1 (x86_64):** installing, updating from
  0.10.1 and between builds, uninstalling and installing again keep settings, packages,
  groups and devices; DSM creates the shared folder `SPK` and gives the package's user
  access. The interface of the app was used through DSM's web server with a signed-in
  administrator, as the app in a DSM window uses it: uploading in pieces, a group with a
  device, the home network and back with a restart of the service, Package Center on the
  same NAS connected in one click, a package uploaded through the app installed from it.
  The app itself was clicked through in a browser with a stand-in for DSM's sign-in
  (`cargo xtask ui-preview`), in both languages, light and dark; not yet in a real DSM
  window. Found on the way: DSM keeps the input of a CGI program open after the body,
  so reading to its end never finished; kernel 4.4 of DSM 7.2 offers neither Landlock nor
  seccomp.
- **The corrections of 0.11.1 on Virtual DSM 7.4.1 (x86_64),** each compared with 0.11.0:
  25 of 80 sign-ins got a token with a dot, with which the app of 0.11.0 said signed out;
  with 0.11.1 it works. Of 30 settings saved in a row, 22 took effect with 0.11.0 and all
  30 with 0.11.1. For the link an icon in a private feed has one hour later, DSM gave its
  shopping bag, although the server accepted the link; with 0.11.1 the links stay the same
  and DSM gives the icon, also for an update of an installed package. Updating from 0.11.0
  keeps settings, packages, feeds and keys, and links from older lists go on working.
- **Beta versions and links with Package Center of Virtual DSM 7.4.1,** with 0.10.0 and
  0.10.1, the server on another machine and `public_url` set to a name that does not
  resolve. With 0.10.0 DSM filed the beta version under `beta_packages`, where the code
  of Package Center does not look for updates of other sources, and the download
  through the link to that name failed. With 0.10.1 the entry was under `packages`,
  the link led to the address DSM had asked, and the update from 1.0-1 to the beta
  version 1.1-2 went through. The earlier tests had installed beta versions through the
  interfaces and not the user interface, which is why this was not noticed.
- **The systemd units** on Debian 13, from the `.deb`: the service with a port,
  socket activation without any network, and MCP over its socket, with admitted
  and refused users. This uncovered a real mistake: with `PrivateUsers=yes` the
  kernel reports all strangers as one user, and one of them was let in.
- **The static amd64 program:** 18.9 MB with aws-lc-rs instead of ring, with the same
  memory when idle (16.5 MB in 0.10.1, 7.6 MB in 0.1, 9.8 MB with TLS from 0.5, more
  with the database clients). With 300 packages of 1 MB, with icons, the
  server needs 10 MB of memory and the keeper 6.5 MB, 10 MB with a data folder. The
  first start takes 1.7 s (0.5: 4 s), because every package is read by a process of its
  own; a restart with a data folder takes 0.06 s. The whole list of 300 packages is
  answered in less than a millisecond.
- **Landlock:** all tests of program, storage and sandbox also ran in a virtual
  machine whose kernel enforces it.
- **The `.deb`** under systemd on Debian 12 and 13, Ubuntu 22.04 and 24.04, newly
  installed and as an update of a running 0.1.1, on every change and before every
  release: user and data folder, adding, refusing strangers, MCP, restarting,
  stopping, removing, and whether both layers of the sandbox are active. This
  uncovered three mistakes, all corrected: under systemd before 255 the unit switched
  the sandbox off, MCP kept running the old version after an update, and stopping did
  not wait for the second process. A test found that this process inherited the
  sockets passed by systemd. `sudo -u` could not be tried in the containers.
- **The container image** is also tried on every change and before every release:
  read-only, without capabilities, as an ordinary user, with and without a
  configuration and a data folder. A package of 1 GB is checked and stored within a
  limit of 128 MB. 0.1.0 was published without that and did not start without one.
- **A large upload:** 1 GB takes 5.5 s over loopback; the server then needs 11 MB of
  memory and the keeper 9 MB.
- **The files of release 0.1.0:** checksums and attestations are valid, and a
  changed file is noticed.
- **Disk access:** in the idle state, and while lists are requested, the kernel
  reports no access to the folder and no byte read or written. A container health
  check made Docker write 4 KB each time, so the image contains none.
- Linting five real packages built with spksrc and with other tools.

## Not tested yet

- Clicking through Package Center; the tests called the interfaces behind it.
- Taking over packages from a real Forgejo or Gitea, webhooks sent by a real server.
- Uploads with a real build of spksrc; what it sends was rebuilt from its source.
- Power failures and faulty disks; only killed processes and damaged files.
- Real Synology devices and other DSM versions; arm64 beyond the automatic tests.
- The compose file and reverse proxies, including nginx with a Unix socket.
- MCP with actual assistants, also over the network; only protocol messages were tested.
- An upload by a real workflow of GitHub or Forgejo without a secret, and a real
  attestation of a package. Tried were the keys of github.com fetched by the service, a
  real attestation of a release of Smart NAS Depot, and a server of our own that signs statements.
- The image for arm64 beyond the program in it.
