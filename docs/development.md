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
