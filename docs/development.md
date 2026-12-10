# Development

This document tells you how to build, test and run tmploc from the source
code.

## 1. Requirements

You must have:

- The Rust toolchain, version 1.85 or later.
- GTK 4 (`gtk4` package).
- `gtk4-layer-shell` (`gtk4-layer-shell` package).
- `pkg-config`.

To install the requirements on Arch Linux, use this command:

```sh
sudo pacman -S --needed rust gtk4 gtk4-layer-shell pkgconf
```

## 2. Build

To build a debug version, use this command:

```sh
cargo build
```

To build a release version, use this command:

```sh
cargo build --release
```

## 3. Run

1. Make sure that you are in a Wayland session.
2. Run tmploc:

   ```sh
   cargo run
   ```

3. Push Escape to close the window.

To get a normal window instead of a layer-shell overlay, use this
command:

```sh
cargo run -- --no-layer-shell
```

## 4. Logs

tmploc writes logs to standard error. The default level is `info`. To
change the level, set the `TMPLOC_LOG` variable:

```sh
TMPLOC_LOG=debug cargo run
```

## 5. Checks before a commit

Do these checks before each commit:

1. Format the code:

   ```sh
   cargo fmt
   ```

2. Examine the code for problems:

   ```sh
   cargo clippy --all-targets
   ```

   Correct all warnings.

3. Run the tests:

   ```sh
   cargo test
   ```

## 6. Commit messages and documentation

Write all commit messages and all documentation in ASD-STE100 Simplified
Technical English. Use these rules:

- Write short sentences. A procedure sentence has a maximum of 20 words.
  A description sentence has a maximum of 25 words.
- Use the active voice.
- Write one instruction in each sentence.
- Use the imperative form for instructions.
- Use one word for one meaning.

Write the first line of a commit message as an instruction. For example:
"Add the theme parser".

## 7. Releases

A release has these files:

- `tmploc-VERSION-ARCH-linux`: the binary for one architecture, for
  example `tmploc-0.2.0-aarch64-linux`.
- `latest.json`: the version, the URL of the release notes and, for each
  binary, its URL and its SHA-256 checksum.
- `latest.json.minisig`: the minisign signature of `latest.json`.

The updater downloads `latest.json` and its signature, and examines the
signature with the public key in `src/config.rs`. Then it downloads the
binary and examines its checksum. If one of these checks fails, tmploc
does not install the binary.

```json
{
  "version": "0.2.0",
  "notes": "https://github.com/lassedtu/tmploc/releases/tag/v0.2.0",
  "assets": {
    "aarch64-linux": {
      "url": "https://github.com/lassedtu/tmploc/releases/download/v0.2.0/tmploc-0.2.0-aarch64-linux",
      "sha256": "…"
    }
  }
}
```

To make a release:

1. Set the new version in `Cargo.toml`, run `cargo build`, and commit.
2. If you have binaries for other architectures, put them in `dist/`.
3. Run `scripts/release.sh VERSION`.

The script runs the tests, builds the binary, writes and signs
`latest.json`, adds a tag and publishes the GitHub release.

The signing key is `~/.local/share/tmploc-release/minisign.key`. It is
not in the repository.

> **CAUTION:** Keep the signing key safe. If you lose it, the installed
> copies of tmploc cannot verify new releases. If somebody else gets it,
> they can sign a release that tmploc installs.

### 7.1. The install steps

- **Standalone binary** (for example `~/.local/bin/tmploc`): tmploc
  downloads the new binary into the same folder and runs
  `--version` on it. Then it renames the old binary to
  `tmploc.previous` and puts the new binary in its place. The old
  binary then starts the new daemon. If the new daemon does not start,
  the old binary puts itself back.
- **pacman package:** tmploc does not change files that pacman owns.
  It opens a terminal with `paru -Syu tmploc`, `yay -Syu tmploc` or
  `sudo pacman -Syu tmploc`.
