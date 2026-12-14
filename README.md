<img align="right" width="112" alt="UColor" src="extra/icons/ucolor.svg">

# UColor

Pick a screen color on BSD, Linux, macOS, or Windows. Open UColor from your applications
menu to keep it handy, or run it in a terminal for a single pick.

UColor is a fork of [xcolor](https://github.com/Soft/xcolor), the X11 color
picker by Samuel Laurén, Callum Osmotherly, and other contributors.
Existing `xcolor` scripts work with the same options and output formats.

```sh
ucolor                     # pick once and print a hex color
ucolor --tray              # keep the tray icon running
ucolor -clipboard          # copy without a trailing newline or terminal output
ucolor -n                  # print without a trailing newline
xcolor -f rgb              # print rgb(255, 0, 100)
ucolor -c '%{r},%{g},%{b}' # print 255,0,100
```

`-s` is shorthand for `-clipboard`. Use `-n` or `--no-newline` when piping to another command.

## Pick from the desktop

Open UColor.app on macOS, double-click ucolor.exe in Windows Explorer, or
launch UColor from the Linux applications menu. Each pick copies the hex
value without a trailing newline.

Click the eyedropper or press **Cmd+Shift+K** on macOS, **Win+Shift+K** on
Windows, or **Super+Shift+K** on Linux. Press **Esc** to cancel and keep
the clipboard unchanged. On Wayland, the desktop may ask you to approve
or change the shortcut. If the shortcut is unavailable, use the icon.

Right-click the icon and check **Start at Login** to start the tray when
you sign in. It's off by default. Uncheck it to disable startup, or choose
**Quit UColor** to close the tray for this session.

On macOS, the first pick requests Screen Recording access. KDE uses its
built-in tray. GNOME needs the [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/).
If a click opens the panel menu, choose **Pick a Color** or middle-click
the icon to pick directly. Without a tray host, UColor opens the picker once.
The Linux launcher's **Pick a Color** action also runs once.

Terminal commands keep their one-shot behavior unless you pass `--tray`.
Tray mode uses the default hex format and takes no other options.

## Install

Choose the file for your system from [Releases](https://github.com/void717doll/ucolor/releases).
Use `i686` on 32-bit x86 systems. Linux packages also install the
`xcolor` command and conflict with a separate xcolor package.

- Debian or Ubuntu — run `sudo apt install ./ucolor*.deb`.
- Fedora — run `sudo dnf install ./ucolor*.rpm`.
- Arch — run `sudo pacman -U ./ucolor*.pkg.tar.zst`.
- FreeBSD, OpenBSD, NetBSD, or DragonFly BSD — download the executable
  matching your OS release and architecture. Rename it to `ucolor`,
  run `chmod +x ucolor`, then run `./ucolor`. Install the X11, X11-XCB,
  XCB, and Xcursor runtime libraries.
- macOS — open the `.pkg` to install UColor.app and the command-line tools.
  Builds target macOS 10.15 on Intel and 11 on Apple Silicon.
  The installer is unsigned and the app is ad hoc signed and unnotarized.
- Windows — save the x86 or x64 executable as `ucolor.exe`. Run
  `.\ucolor.exe -clipboard` in PowerShell to copy the selected color.

## Desktop support

The circular X11 magnifier highlights the center pixel on a grid.
Set magnification with `-S` (default 8) and width with `-P` (default 255).
Even widths round up to the next odd number.

- **X11** supports `-s primary` and `-s secondary` as well as the clipboard.
- **Wayland** uses GTK 3 for the circular preview and GIO for desktop portals.
  UColor captures the desktop with `grim` first, then tries the screenshot portal.
  Your portal may save a screenshot in Pictures. If the preview is unavailable,
  UColor tries the desktop's PickColor tool and then `hyprpicker`.
  Clipboard output needs `wl-copy` from `wl-clipboard`. Use `-s primary`
  if the compositor supports it.
- **macOS** shows the menu bar icon without Screen Recording access.
  Click the eyedropper to request access. If no prompt appears, click again
  to open Screen Recording settings and enable UColor. Terminal commands
  stay quiet and need permission for the terminal running them.
  Once authorized, it removes temporary snapshots after loading them.
- **Windows** uses the circular cursor over the desktop. Press Escape or
  right-click to cancel.

Wayland fallback pickers control their own appearance. On BSD or Linux, set
`XCOLOR_FOREGROUND=1` to keep the clipboard process in the foreground.
A cancelled pick produces no color. Scripts can check for an empty result.

```sh
color=$(ucolor) || exit 1
[ -n "$color" ] && printf 'Selected %s\n' "$color"
```

## Build from source

Install Rust with Cargo. On Windows, install the Visual Studio C++ build
tools and run `cargo build --release --locked` to produce
`target/release/xcolor.exe`.

On Unix, install Make. On macOS, install Xcode Command Line Tools.
On Linux and BSD, install Python 3 to build the XCB bindings. UColor runs without Python.
On Debian or Ubuntu, install the build dependencies with
`sudo apt install build-essential pkg-config python3 libx11-dev libx11-xcb-dev libxcb1-dev libxcursor-dev`.
On Fedora, install `gcc make pkgconf-pkg-config python3 libX11-devel libxcb-devel libXcursor-devel`.

```sh
cargo test --locked
make
./target/release/xcolor
make install PREFIX="$HOME/.local"
```

Run `make package` to write packages to `dist/`. On Linux, install
`dpkg-dev` and `rpm` on Debian or Ubuntu to build all formats.
Use `make deb`, `make rpm` (requires `rpm-build` on Fedora), or
`make tarball` for one format.

On Arch, run `cd packaging/arch && makepkg -si` from the repository root.

### BSD builds

Use the system Make and install Rust, Python 3, pkg-config, and the X11,
X11-XCB, XCB, and Xcursor libraries. On FreeBSD and DragonFly BSD, run
`pkg install rust python3 pkgconf libX11 libxcb libXcursor` as root.
On OpenBSD, install the X sets and run `pkg_add rust python`, choosing Python 3.
On NetBSD, use the X sets and install Rust, Python 3, and pkgconf from
pkgsrc. Make sure `python3` is on your PATH for the XCB build.

Run `make package` to build a tarball for the current BSD release.
Wayland support depends on the picker and clipboard tools available on your system.

## Versioning

To enable automatic patch bumps in a fresh clone, run
`git config --local core.hooksPath .githooks`. The pre-commit hook updates
Cargo and the Arch package together. Run **Draft release** in GitHub Actions
to build packages and executables for a commit. The release title uses
`ucolor: <short hash>`. Review the draft before publishing.

## Formatting

By default, the color values will be printed in lowercase hexadecimal format.
The output format can be changed using the `-f NAME` switch. Supported format
names are listed below:

| Format Specifier | Description                               | Example               | Custom Format Equivalent |
| ---------------- | ----------------------------------------- | --------------------- | ------------------------ |
| `hex`            | Lowercase hexadecimal (default)           | `#ff00ff`             | `#%{02hr}%{02hg}%{02hb}` |
| `HEX`            | Uppercase hexadecimal                     | `#00FF00`             | `#%{02Hr}%{02Hg}%{02Hb}` |
| `hex!`           | Compact lowercase hexadecimal<sup>1</sup> | `#fff`                | Not expressible          |
| `HEX!`           | Compact uppercase hexadecimal<sup>1</sup> | `#F0F`                | Not expressible          |
| `rgb`            | Decimal RGB                               | `rgb(255, 255, 255)`  | `rgb(%{r}, %{g}, %{b})`  |
| `plain`          | Decimal with semicolon separators         | `0;0;0`               | `%{r};%{g};%{b}`         |

**1**: The compact form refers to CSS three-letter color codes as specified by [CSS
Color Module Level 3](https://www.w3.org/TR/2018/PR-css-color-3-20180315/#rgb-color).
If the color is not expressible in three-letter form, the regular six-letter
form will be used.

## Custom Formats

The `-f` switch provides quick access to some commonly used formatting options.
However, if custom output formatting is desired, this can be achieved using the
`-c FORMAT` switch. The `FORMAT` parameter specifies a template for the output
and supports a simple template language.

`FORMAT` templates can contain special expansions that are written inside
`%{...}` blocks. These blocks will be expanded into color values according to
the specifiers defined inside the block. Here are some examples of valid format
strings and what they might translate to:

| Format String            | Example Output     |
| ------------------------ | ------------------ |
| `%{r}, %{g}, %{b}`       | `255, 0, 100`      |
| `Green: %{-4g}`          | `Green: ---7`      |
| `#%{02hr}%{02hg}%{02hb}` | `#00ff00`          |
| `%{016Br}`               | `0000000000000011` |

Expansion blocks in format strings always contain a channel specifier (`r` for
red, `g` for green, and `b` for blue). Additionally, they can contain an
optional number format specifier (`h` for lowercase hexadecimal, `H` for
uppercase hexadecimal, `o` for octal, `B` for binary, and `d` for decimal) and
an optional padding specifier consisting of a character to use for padding and
the length the string should be padded to. We can use these rules to decode the
above example string:

``` text
  %{016Br}
    | |||
    | ||`- Channel (red)
    | |`-- Number format specifier (binary)
    | `--- Padding length (16)
    `----- Character to use for padding (0)
```

In the output, we get the contents of the red color channel formatted in binary
and padded with zeroes to be sixteen characters long.

## Issues

Bugs & Issues should be reported at [GitHub](https://github.com/void717doll/ucolor/issues).
