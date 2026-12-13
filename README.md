# yetinanny

The domain blocker of [Yeti Linux](https://luckytoshine.github.io/yetilinux/), a free NixOS-based system with KDE Plasma 6 for school computer labs. It is a Rust rewrite of Linux Mint's [mintnanny](https://github.com/linuxmint/mintnanny) 1.6.2, built with [Slint](https://slint.dev). It opens in Spanish, like the Yeti Linux website, and also speaks English.

An admin types a domain such as `tiktok.com`; once the system is rebuilt, the lab machine resolves it to `0.0.0.0` and `::`, so browsers cannot open it.

## How it works on NixOS

mintnanny ran as root and appended lines to `/etc/hosts`. On NixOS that file is a read-only link into the Nix store, generated from `networking.extraHosts`, so nothing can append to it. yetinanny splits the job in two:

1. The app edits a plain list, `/var/lib/yetinanny/blocked-domains`, one domain per line.
2. `nixos-module.nix` reads that list while the system is evaluated and turns each domain into two `/etc/hosts` lines through `networking.extraHosts`:

   ```
   0.0.0.0 tiktok.com # yetinanny
   :: tiktok.com # yetinanny
   ```

The change takes effect at the next `doas nixos-rebuild switch`. While the saved list and `/etc/hosts` differ, the app shows "Cambios sin aplicar" and an "Aplicar ahora" button that opens Konsole with that command (doas asks for the admin's password there). When Konsole closes, the app checks `/etc/hosts` again.

Why this design: it is the smallest one that keeps NixOS's rule that `/etc/hosts` comes from the configuration. A plain list is easy to read, back up and edit by hand; the module keeps the Nix side to a few lines; and no root GUI, polkit policy or daemon is needed. The module creates the list as `root:wheel 0664`, so admins (group `wheel`, such as `itadmin`) can edit it as themselves and students cannot. The module skips any line that is not a plain domain name, so a hand-edited file cannot inject other `/etc/hosts` entries.

Limits: reading a file outside the Nix store needs impure evaluation. That works with channels, which is how Yeti Linux is built; a flake would refuse it. Blocking through `/etc/hosts` does not stop a browser that resolves names itself over DNS-over-HTTPS.

### Install

Copy or clone this repository next to `configuration.nix` and add the module to its `imports`:

```nix
imports = [ ./yetinanny/nixos-module.nix ];
```

The module also adds the app to `environment.systemPackages`. Then run `doas nixos-rebuild switch` once to create `/var/lib/yetinanny`.

## Behavior

- Spanish by default, whatever the system locale; `yetinanny --lang en` starts in English. The Spanish text is written in `ui/yetinanny.slint` inside `@tr(...)`, and `lang/en/LC_MESSAGES/yetinanny.po` holds the English; both are compiled into the binary.
- `yetinanny --file PATH` edits another list (for testing).
- Typing a domain follows mintnanny: all whitespace is removed, one leading `www.` is dropped, and the name must start with a letter or digit, contain only letters, digits, dots and hyphens, contain a dot, not end with a dot or hyphen, keep each label at 63 characters or less and the whole name at 255 or less. For a `name.ext` domain, `www.name.ext` is blocked too.

### Changes from mintnanny

- The list lives in `/var/lib/yetinanny/blocked-domains` and reaches `/etc/hosts` through the NixOS module, instead of `os.system("echo ... >> /etc/hosts")` as root. No `/etc/hosts.mintnanny.backup`, no `pkexec`, no polkit policy.
- mintnanny listed, and removed, every `/etc/hosts` line containing `0.0.0.0`, including lines of other programs. yetinanny only reads its own list, and only its own `# yetinanny` lines in `/etc/hosts`.
- mintnanny wrote `127.0.0.1` but read `0.0.0.0`; yetinanny writes `0.0.0.0` and also `::` for IPv6.
- Adding a domain that is already blocked does nothing; mintnanny added a second row.
- The list is sorted once after loading and kept sorted on insert; mintnanny's GTK model re-sorted on every row, which took 91 s for 10,000 domains.
- The domain is typed in a field on the main window instead of a dialog, and the error appears under the field instead of in a second dialog.
- The validator rejects text with a line break. mintnanny's regex ends in `$`, which in Python also matches before a final `\n`, so its `is_valid_domain("ab.c\n")` was true. The app never reached this case, because it removed whitespace first.

## Build

```sh
nix-shell --run 'cargo run -- --file /tmp/blocked-domains'   # development
nix-shell --run 'cargo fmt --check && cargo clippy -- -D warnings && cargo nextest run'
nix-build                                                    # package: bin, .desktop file, icon
```

The domain logic (validation, parsing and writing the list, reading `/etc/hosts`) lives in `src/blocklist.rs`, apart from the UI, with its unit tests.

The original Python implementation is in the upstream history (`upstream/master`, `linuxmint/mintnanny` 1.6.2).

## License

GPL-3.0-or-later, as mintnanny (© Clement Lefebvre, Linux Mint). Slint is used under its GPLv3 option.
