# Tetris

[![CI](https://github.com/maoacr/tetris-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/maoacr/tetris-rust/actions/workflows/ci.yml)

<img width="1837" height="1167" alt="tetris-preview" src="https://github.com/user-attachments/assets/6ce34b10-5880-46d2-9104-51394ee15161" />
<img width="1735" height="1075" alt="tetris-config-color-ambar" src="https://github.com/user-attachments/assets/027e8947-3a37-417b-96d6-410028f6f543" />
<img width="1760" height="1072" alt="tetris-config-color-magenta" src="https://github.com/user-attachments/assets/566faabc-ffee-4648-a019-e4d881a62f03" />
<img width="1733" height="1042" alt="tetris-config-color-verde-ultramarino" src="https://github.com/user-attachments/assets/047b45cf-df02-4b54-b28c-e6fdd5c3e57c" />
<img width="1791" height="1084" alt="tetris-config" src="https://github.com/user-attachments/assets/5b035f3c-9d2a-4722-96b3-8f84a7bacb0e" />



A complete Tetris for macOS and Windows, written in Rust and rendered with
[GPUI](https://gpui.rs), the GPU-accelerated UI framework behind Zed.

**It runs on a MacBook Pro with an Intel processor.** That is the machine it was
written on and the one it is tuned for: the profile and renderer choices are
measured against an Intel Core i9-9880H with integrated Intel UHD Graphics 630
driving a 3072x1920 Retina display. The released bundle is universal, so it also
runs natively on Apple Silicon.

The rules are the standard ones: seven tetrominoes, Super Rotation System with
wall kicks, a seven-bag randomizer, lock delay, twenty speed levels, and the
usual scoring table including back-to-back Tetrises and combos.

## Install

Download the latest zip for your platform from
[Releases](https://github.com/maoacr/tetris-rust/releases).

On macOS, unzip it and drag `Tetris.app` into your Applications folder. On
Windows, unzip it anywhere and run `Tetris.exe`.

The build is **not signed or notarised**, so the first launch needs one extra
step. macOS will otherwise say the app is damaged, which it is not — it simply
has no developer certificate attached.

On macOS 15 (Sequoia) and newer, try to open it once and let it be blocked, then
go to **System Settings → Privacy & Security**, scroll to the message about
Tetris, and click **Open Anyway**. The old Control-click → Open shortcut was
removed in Sequoia and no longer works.

Either way, from a terminal this does the same thing in one line:

```sh
xattr -dr com.apple.quarantine /Applications/Tetris.app
```

## Requirements

To run the released build:

- macOS 11 or newer, on an **Intel** or an Apple Silicon Mac, or
- Windows 10 or newer on x86_64

To build it yourself, additionally:
- A recent stable Rust toolchain (`rustup update stable`)
- Xcode with the Metal Toolchain component installed:

  ```sh
  xcodebuild -downloadComponent MetalToolchain
  ```

  GPUI compiles its Metal shaders at build time. Xcode 26 ships the Metal
  compiler as a separate download, and without it the build fails with
  `cannot execute tool 'metal' due to missing Metal Toolchain`.

A second GPUI detail is worth knowing before changing dependencies: `font-kit`
is **not** one of `gpui_platform`'s default features, and on macOS it is what
supplies the glyph rasterizer. Without it the application builds, opens, lays
out and draws every shape correctly, and renders no text at all. It is enabled
explicitly in `crates/tetris/Cargo.toml`.

## Running

```sh
cargo run --release -p tetris
```

To build a proper application bundle:

```sh
./scripts/bundle.sh
open target/Tetris.app
```

The bundle is worth building on a dual-GPU Mac. Its `Info.plist` sets
`NSSupportsAutomaticGraphicsSwitching`, which tells macOS the game is happy on
the integrated GPU. A bare binary does not carry that key, so opening a Metal
device wakes the discrete GPU — a real cost in battery and heat for a game that
draws a few hundred rectangles.

## Controls

| Key | Action |
| --- | --- |
| ← → | Move the piece sideways |
| ↓ | Soft drop (one point per row) |
| ↑ | Rotate 90° clockwise |
| Space | Hard drop (two points per row) |
| Esc | Pause, or go back |
| ↑ ↓ / Return | Navigate and activate menu items |
| ← → | Move a slider in Settings |
| ⌘Q | Quit |

Held keys repeat on the game's own schedule rather than the system's: sideways
movement starts repeating after 150 ms and then moves every 40 ms, and soft drop
descends every 50 ms. The operating system's key repeat is deliberately ignored,
because its first repeat lands roughly half a second after the press and its
rate is a system-wide typing preference — both far too slow to place a piece.

## Look

The window is a single rounded sheet of glass over whatever macOS blurs behind
it. Nothing inside is boxed: the type, the spacing and the board carry the
structure, and only the selected control is drawn.

- **Light and dark.** Settings offers light, dark, or following the system; the
  system option switches along with macOS while the game is running.
- **Window transparency** and **piece transparency** are sliders from 0 to 100.
  Both take effect as they move, so the track doubles as the preview: dragging
  the window's opacity restyles the window under the hand dragging it. Drag the
  track, or select it and use the arrow keys.
- **The pieces have no colours.** They are a single dark grey, kept legible by
  the outline every block carries rather than by hue. That outline is also what
  keeps them readable at a low opacity: at zero they become wireframes rather
  than disappearing.
- **A cleared line is marked where it was.** Once the stack falls, nothing on
  the board says which lines went, so the rows are highlighted at the positions
  they held before the collapse. With a single colour on the board, this is the
  only feedback that a line went at all.

## Sizing

Nothing has a fixed size. The board is measured from the window, so the game is
equally at home filling the screen and parked in a narrow column beside
something else. Everything else is measured from the board, which keeps the
proportions intact at every size.

There are three layouts, and the window picks one:

| Window | What is drawn |
| --- | --- |
| Roomy | Board, with the readings and the key reference beside it |
| Under ~520 wide | Board, with the readings underneath |
| Under ~430 wide or ~520 tall | The board, and nothing else |

The smallest layout is the game and nothing but the game: the score, the
previews and the key reference all step aside so the board gets the whole
window. Growing the window back trades a little board size for the readings
returning, which is the one place where a bigger window gives a smaller board —
deliberately, and covered by a test that says so.

Blocks stay between 11 and 48 points: past that a bigger window gains nothing
but margin.

## Layout

```
crates/
  tetris-core/    the rules and the saved data, with no user interface
  tetris/         the window, the drawing, and the keyboard
```

`tetris-core` never mentions a window, a GPU, or a pixel, so a whole game can be
played out in a test without opening anything. That is not only tidiness: it
means the rules can be tested on a machine that cannot compile Metal shaders.

```
tetris-core/src/
  game/
    tetromino.rs   the seven shapes and the SRS wall-kick tables
    board.rs       the playfield, collisions, and line clearing
    randomizer.rs  the seven-bag piece source
    scoring.rs     levels, gravity speed, and the points a clear is worth
    state.rs       gravity, lock delay, scoring, and the two ways a game ends
    input.rs       key auto-repeat
  persistence/
    store.rs       atomic, private, damage-tolerant file writes
    scores.rs      the ten best games
    settings.rs    player preferences
```

## The icon

`assets/icon.svg` is the source: the same black to ultramarine green the window
is tinted with, and a T drawn from the same kind of rounded rectangle the game
draws its blocks with. It is geometry rather than type, so it stays crisp at
sixteen points and needs no particular font to be installed.

`assets/AppIcon.icns` is committed, so building the app needs no image tooling.
After changing the artwork, regenerate it:

```sh
brew install librsvg   # only needed for this step
./scripts/make-icon.sh
```

## Tuning for this machine

This build is tuned for an Intel Core i9-9880H with an Intel UHD Graphics 630
and a Radeon Pro 5500M, driving a 3072×1920 Retina display. The choices that
follow from that hardware:

- **`target-cpu=skylake`** in `.cargo/config.toml`. Coffee Lake is a Skylake
  derivative, so this unlocks AVX2, FMA and BMI2. It is written out rather than
  `native` so the build stays reproducible.
- **Fat LTO and one codegen unit** in the release profile. The CPU has cache to
  spare and sixteen threads to compile with.
- **`panic` stays at `unwind`.** GPUI's text layout uses `catch_unwind`, so
  `panic = "abort"` would turn a recoverable layout failure into a crash.
- **The integrated GPU is preferred** through the bundle's Info.plist, as above.
- **Flat fills, no per-block shadows.** The UHD 630 is shading four million
  pixels; blur and shadow on two hundred blocks cost fill rate that the game has
  no use for. The window gradient is one element drawn once, not one per panel.
- **Nothing is redrawn unless something changed.** The game loop ticks at 60 Hz
  — the panel's refresh rate — and calls for a repaint only when a tick actually
  moved something. An idle board does no GPU work at all.
- **Speed past level 15 drops several rows per tick** instead of ticking faster.
  A tick shorter than a frame could never be seen, and waking a thermally
  constrained i9 thousands of times a second to deliver invisible frames is pure
  waste.
- **Frame-rate ceilings while inactive, in Low Power Mode, and under thermal
  pressure**, set through `WindowOptions`. This laptop shares a thermal budget
  between CPU and GPU and throttles under sustained load; a backgrounded game
  gives those frames back.
- **Switching away pauses the game.** The player cannot see the board or release
  a held key, so continuing to run serves nobody.

## Accessibility

- Every control is reachable and operable from the keyboard alone. Menus move
  with the arrow keys and activate with Return, and the selection is marked by
  border, fill and font weight together — never by colour alone.
- The element tree carries AccessKit roles and labels: the menus are menus, the
  records are a list with positions, the pause panel is a dialog, and the
  confirmation before erasing records is an alert.
- Announcements — a line clear, a level, a pause, the end of a game — are
  published through a live region so a screen reader reads them as they happen.
- The board is described in one sentence ("Pieza T en la columna 4. Pila de 7
  filas.") rather than as two hundred labelled cells. A cell-by-cell tree is
  technically more complete and practically unusable.
- **High contrast** draws every block with its piece's letter. Since every block
  is the same grey, that letter is the only thing telling the seven shapes apart
  once they have landed. High contrast also raises both transparency sliders
  from below, so a player who asked for legibility cannot end up with a window
  and blocks they are unable to see because a slider was left near zero.
- **Ghost piece** (on by default) outlines where the piece will land, which is
  the single largest help to players who find it hard to judge a falling piece's
  column.
- **Reduce motion** is available for players who would rather the board stayed
  still.
- The transparency sliders are real sliders to assistive technology, with a
  role, a range and their current value, and they are operable from the keyboard
  alone.

## Saved data

Records and settings live where each platform reserves space for an
application's own data: `~/Library/Application Support/Tetris` on macOS,
`%APPDATA%\Tetris` on Windows, and `$XDG_DATA_HOME/tetris` elsewhere. Clearing
the records is in Settings, behind a confirmation.

The store takes three precautions:

- **A save never corrupts the previous one.** Writes go to a temporary file in
  the same directory, are flushed to disk, and only then renamed over the
  target. A reader sees either the old file or the new one, never a mix.
- **Saved files stay private.** On Unix the directory is created `0700` and the
  files `0600`, explicitly rather than by umask. Windows has no such mode bits;
  there the privacy comes from the location, inside the user's own profile.
- **A damaged file never takes the game down.** Anything unparsable or
  implausibly large is moved aside rather than parsed or deleted, and the game
  continues with defaults. Values read from disk pass through the same
  validation as fresh ones, so a hand-edited file cannot put control characters,
  impossible levels, or an out-of-range opacity on screen.

If you ever find a `settings.json.unreadable` beside the settings, that is the
quarantine working: a file the current build could not parse was set aside
rather than overwritten. It is safe to delete.

Neither crate opens a network connection, and both are `#![forbid(unsafe_code)]`.

## Tests and CI

```sh
cargo test -p tetris-core   # the rules, in under a second
cargo test --workspace      # everything, including the layout
```

The rules are covered end to end — rotation and kicks, line clears, lock delay
and its reset budget, the scoring table, level progression, both ways a game
ends — along with the store's atomicity, permissions and damage handling, and
the responsive layout's sizing.

`.github/workflows/ci.yml` runs on every push and pull request, in two jobs:

- **Rules and saved data**, on Linux. The core crate has no user interface, so
  it compiles and tests anywhere in about a minute. This is the fast feedback
  loop, and it exists because of the crate split.
- **Application**, on an Intel macOS runner. Lints, tests and builds the whole
  workspace in both profiles, and checks that the Apple Silicon half of the
  universal build still compiles.
- **Application (Windows)**, on a Windows runner. It lints and tests the rules
  and builds the whole application, which is how the Windows claim below is
  known to hold rather than assumed.

Warnings are errors in CI. A warning nobody is forced to read is a warning that
stays.

## Windows

The game builds and runs on Windows, and every release carries a Windows zip
alongside the macOS one. CI builds it on a Windows runner on every push, so the
claim is checked rather than asserted.

Two differences are worth knowing:

- The window's frosted backdrop is a macOS effect. On Windows the tint still
  applies but there is no blur behind it, so the look is flatter.
- The executable is unsigned, so SmartScreen warns about an unknown publisher.
  Users can proceed through **More info → Run anyway**, but it is a poor first
  impression, and the fix is a certificate rather than any amount of Rust.

## Releases

Pushing a `v*` tag builds a universal macOS bundle and a Windows executable in
parallel, then publishes both as a GitHub Release with their SHA-256 checksums:

```sh
# The tag has to match the version in Cargo.toml; the workflow refuses to
# publish a build labelled with a version it does not carry.
git tag v1.0.0
git push origin v1.0.0
```

`.github/workflows/release.yml` can also be run by hand from the Actions tab
with a tag as input.

Locally, `./scripts/bundle.sh` builds for this machine only, which is quick.
`./scripts/bundle.sh --universal` builds both architectures and `lipo`s them
together, the way the release does.

Neither artifact is **signed**. That is fine for a build you compiled yourself,
and it is the main thing standing between this and something other people can
install without a warning: macOS calls an unsigned app damaged, and Windows
calls it an unknown publisher. Both are solved with certificates — an Apple
Developer Program membership and a Windows code-signing certificate — not with
code.

## Known limitations

- The name field on the game-over screen takes printable characters and
  backspace. It does not handle composed input, so a name typed through an input
  method will not appear.
- There is no hold queue and no T-spin scoring. Neither is part of the original
  game, and neither was asked for.
