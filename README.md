<img align="right" width="112" alt="UColor" src="extra/icons/ucolor.svg">

# UColor

Pick a screen color on Linux or macOS. Open UColor from your applications
menu to copy the hex value, or run it in a terminal to print the value.

UColor is a fork of [xcolor](https://github.com/Soft/xcolor), the X11 color
picker by Samuel Laurén, Callum Osmotherly, and other contributors.
Existing `xcolor` scripts work with the same options and output formats.

```sh
ucolor                     # print a hex color
ucolor -clipboard         # copy without a trailing newline or terminal output
ucolor -n                  # print without a trailing newline
xcolor -f rgb              # print rgb(255, 0, 100)
ucolor -c '%{r},%{g},%{b}' # print 255,0,100
```

`-s` is shorthand for `-clipboard`. Use `-n` or `--no-newline` when piping to another command.

## Install

Download an artifact for your system from a successful
[build](https://github.com/void717doll/ucolor/actions) and extract the artifact ZIP.

- Debian or Ubuntu — run `sudo apt install ./ucolor_*.deb`.
- Fedora — run `sudo dnf install ./ucolor-*.rpm`.
- Other Linux distributions — extract the tarball and run `./usr/bin/ucolor`
  from the extracted directory. Install the X11, XCB, X11-XCB and Xcursor runtime libraries.
- macOS — unzip the macOS archive. Move UColor.app to Applications.
  For scripts, keep the standalone `ucolor` and `xcolor` together on your PATH.
  The app is signed locally and isn't notarized by Apple.

The Linux packages include `xcolor` and conflict with a separate installation
of that package. The tarball lets you try UColor without replacing it.

## Desktop support

- **Wayland** uses your desktop's PickColor portal through system Python 3
  and PyGObject. Install a portal backend for your desktop. If the portal
  fails, UColor tries `hyprpicker`. Clipboard output needs `wl-copy` from
  `wl-clipboard`. Use `-s primary` if the compositor supports it.
- **X11** uses the original xcolor picker. Set magnification with `-S`
  (default 8) and preview width with `-P` (default 255 pixels).
  Even widths round up to the next odd number. X11 also supports
  `-s primary` and `-s secondary`.
- **macOS** uses the system color sampler and copies to the general clipboard.
  Builds target macOS 10.15 on Intel and 11 on Apple Silicon.

Wayland and macOS control their own previews. On Linux, set
`XCOLOR_FOREGROUND=1` to keep the clipboard process in the foreground.
A cancelled pick produces no color. Scripts can check for an empty result.

```sh
color=$(ucolor) || exit 1
[ -n "$color" ] && printf 'Selected %s\n' "$color"
```

## Build from source

Install Rust with Cargo and Make. On macOS, install Xcode Command Line Tools.
On Debian or Ubuntu, install the build dependencies with
`sudo apt install build-essential pkg-config python3 libx11-dev libx11-xcb-dev libxcb1-dev libxcursor-dev`.
On Fedora, install `gcc make pkgconf-pkg-config python3 libX11-devel libxcb-devel libXcursor-devel`.

```sh
cargo test --locked
make
./target/release/xcolor
make install PREFIX="$HOME/.local"
```

Run `make package` to write archives to `dist/`. On Linux, install
`dpkg-dev` and `rpm` on Debian or Ubuntu to build all formats.
Use `make deb`, `make rpm` (requires `rpm-build` on Fedora), or
`make tarball` for one format.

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
