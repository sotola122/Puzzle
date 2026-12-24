# Installing Puzzle

Releases are listed on the [Releases page](https://github.com/sotola122/Puzzle/releases); [CHANGELOG.md](../CHANGELOG.md) says what changed in each. To build from source instead, clone the repository with [Git LFS](https://git-lfs.com) installed, which holds the Japanese fonts, and run `cargo install --path crates/puzzle-cli --locked` (Rust 1.100.0, see `rust-toolchain.toml`). The source archives GitHub makes do not contain the fonts.

Puzzle is a single binary named `puzzle`. Release builds exist for Linux x86_64 (`x86_64-unknown-linux-gnu`) and Windows x86_64 (`x86_64-pc-windows-msvc`). Other platforms are not supported.

## Installer scripts

Linux:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/sotola122/Puzzle/releases/latest/download/puzzle-cli-installer.sh | sh
```

Windows (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/sotola122/Puzzle/releases/latest/download/puzzle-cli-installer.ps1 | iex"
```

Both scripts download the archive for your platform from the release and put `puzzle` in `$CARGO_HOME/bin` (`~/.cargo/bin` by default). The Linux script also compares the SHA-256 of the archive. They add that directory to `PATH` if needed; set `PUZZLE_CLI_NO_MODIFY_PATH=1` (shell) or pass `-NoModifyPath` (PowerShell) to skip that. Set `PUZZLE_CLI_INSTALL_DIR` to install in the `bin` directory of another place.

To pin a version, replace `latest/download` with `download/v<version>`, for example `download/v0.3.0`.

`puzzle update` installs the latest release over this one, and `puzzle update --check` only says whether there is one. See [Commands](commands.md#puzzle-update).

## mise

```sh
mise use github:sotola122/Puzzle
```

`mise upgrade github:sotola122/Puzzle` updates it. Pin a version with `mise use github:sotola122/Puzzle@0.3.0`. In a `mise.toml`:

```toml
[tools]
"github:sotola122/Puzzle" = "0.3.0"
```

## Manual download

Download `puzzle-cli-x86_64-unknown-linux-gnu.tar.xz` or `puzzle-cli-x86_64-pc-windows-msvc.zip` from the [Releases page](https://github.com/sotola122/Puzzle/releases), compare its SHA-256 with the `.sha256` file next to it, unpack it, and put `puzzle` (`puzzle.exe`) on your `PATH`.

Each archive also contains:

- `README.md`
- `LICENSE-APACHE`
- `NOTICE`: copyright notices for ported and vendored code
- `EPL-2.0.txt`: the Eclipse Public License 2.0, which covers the `elk-layout` component
- `THIRD-PARTY.html`: the licences of every Rust crate linked into the binary

## After installing

```sh
puzzle --version
puzzle init
puzzle build
```

[Getting started](getting-started.md) explains the files `puzzle init` creates.

Puzzle bundles the Inter, Intel One Mono, Noto Sans CJK JP and Noto Sans Mono CJK JP fonts. The `formal` and `classic` designs also need Noto Serif CJK JP: install it on the system, or put the font files in a directory listed under `[fonts] dirs` in `config/build-profile.toml`. `puzzle build` stops with `E_FONT_MISSING` if a configured font is missing.

Draw.io drawings need the draw.io desktop application. If it is not on `PATH` as `drawio`, name its executable in a `.env` file next to `build-targets.toml`. On Windows, where the executable is `draw.io.exe`, that is usually:

```sh
PUZZLE_DRAWIO=C:\Program Files\draw.io\draw.io.exe
```

Keep `.env` out of version control: it describes one machine.

## Uninstalling

Delete the `puzzle` binary from the install directory and the install receipt directory (`~/.config/puzzle-cli`, or `%LOCALAPPDATA%\puzzle-cli` on Windows).
