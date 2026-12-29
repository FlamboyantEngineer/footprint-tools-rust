# Third-party material

The code, examples and pictures of this repository are its own and under the licenses in the
[README](README.md#license). This file lists what comes from elsewhere.

## In this repository

| What | Where | Origin | License |
| --- | --- | --- | --- |
| A subset of DejaVu Sans, embedded in a test PDF | `crates/footprint-tools/tests/data/soic8-microchip-style.pdf`, page 2 | [DejaVu fonts](https://dejavu-fonts.github.io/), based on Bitstream Vera | Bitstream Vera license, [below](#dejavu-sans) |
| Synthetic land pattern drawings and the boards built from them | `crates/footprint-tools/tests/package/explicit/footprint-parity.json` | Drawings `TL-SYN-03-*`, as each entry of the file states | CC0 1.0 |

The two test PDFs show made-up drawings and tables. `make_pdfs.py` beside them writes them.

### Facts taken from documents that are not in this repository

These are dimensions and design values, not copies of drawings, figures or 3D models. None of the
documents is distributed here, and none of their owners has reviewed this library.

| Values | Where | Document |
| --- | --- | --- |
| Dimensions of the built-in outlines | `crates/footprint-tools/src/jedec.rs` | JEDEC and EIA/IEC outlines, as manufacturers commonly publish them |
| Fillet goals, courtyards, hole and pad sizes | `crates/footprint-tools/src/ipc.rs`, [docs/ipc-sources.md](docs/ipc-sources.md) | IPC-7352, May 2023 |
| Optional fabrication and placement tolerances | `crates/footprint-tools/src/ipc.rs` | IPC-7351B, June 2010 |
| Largest default corner radius | `crates/footprint-tools/src/package.rs` | IPC-7351C |
| Resistance codes | `crates/footprint-tools/src/resistance.rs` | IEC 60062 and the EIA-96 table |
| Dimensions of one package | `examples/specs/lqfn-clip.toml` | Texas Instruments drawing VMA0023A (4230225/A) |
| Hole positions of one connector | `examples/specs/connector-2x3.toml` | Molex drawing SD-43045-005 |

IPC, JEDEC, Texas Instruments, Molex and other names identify the documents and parts. They are
trademarks of their owners.

## In the programs built from it

Nothing below is committed here. It is compiled in from the sibling repositories and from
crates.io, so a program that ships the previewer, or a model with markings, ships it too.

| What | Used for | Comes with | License |
| --- | --- | --- | --- |
| Newstroke glyphs | Markings on 3D models, text in the views | `ecad-draw` | CC0 1.0 |
| Geist and Geist Mono | The previewer's interface | `rusty-theme`, feature `geist` | SIL Open Font License 1.1 |
| Liberation Sans and Serif | Text in the previewer's views | `ecad-draw`, feature `liberation-fonts` | SIL Open Font License 1.1 |
| Hack, Ubuntu Light, Noto Emoji, emoji-icon-font and egui-icons | Fallback fonts of the previewer | `epaint_default_fonts` | See the license files of that crate |

Rust crates keep their own licenses. `cargo tree -e normal --workspace -f "{p} {l}"` lists them.

## License texts

### DejaVu Sans

Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. Bitstream Vera is a trademark of
Bitstream, Inc. DejaVu changes are in public domain.

```text
Permission is hereby granted, free of charge, to any person obtaining a copy
of the fonts accompanying this license ("Fonts") and associated
documentation files (the "Font Software"), to reproduce and distribute the
Font Software, including without limitation the rights to use, copy, merge,
publish, distribute, and/or sell copies of the Font Software, and to permit
persons to whom the Font Software is furnished to do so, subject to the
following conditions:

The above copyright and trademark notices and this permission notice shall
be included in all copies of one or more of the Font Software typefaces.

The Font Software may be modified, altered, or added to, and in particular
the designs of glyphs or characters in the Fonts may be modified and
additional glyphs or characters may be added to the Fonts, only if the fonts
are renamed to names not containing either the words "Bitstream" or the word
"Vera".

This License becomes null and void to the extent applicable to Fonts or Font
Software that has been modified and is distributed under the "Bitstream
Vera" names.

The Font Software may be sold as part of a larger software package but no
copy of one or more of the Font Software typefaces may be sold by itself.

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT,
TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL BITSTREAM OR THE GNOME
FOUNDATION BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, INCLUDING
ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF
THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER DEALINGS IN THE
FONT SOFTWARE.

Except as contained in this notice, the names of Gnome, the Gnome
Foundation, and Bitstream Inc., shall not be used in advertising or
otherwise to promote the sale, use or other dealings in this Font Software
without prior written authorization from the Gnome Foundation or Bitstream
Inc., respectively. For further information, contact: fonts at gnome dot
org.
```
