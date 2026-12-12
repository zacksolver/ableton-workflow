# Negative Harmony app icon

**A note mirrored across an axis.** A circle (a ring of 12 ticks, like the circle of fifths) is split
by an amber vertical axis: on the cream half a dark note, on the blue half its mirror image in
cream, positive and negative. Warm walnut tile, in the app's Vintage look.

## Palette

| Colour | Hex | Used for |
|---|---|---|
| Walnut | `#2a1d14` (edge `#4a3424`) | Tile and the dark note |
| Cream enamel | `#efe6d2` | Left half, ticks, mirrored note |
| Blue enamel | `#2f5d8a` | Right half |
| Amber lamp | `#e8a23a` | Mirror axis, top and bottom ticks, Nightly badge |

The Nightly variants add an amber crescent-moon badge at the bottom right.

## Geometry

A 512 × 512 viewBox, clipped to a rounded square with `rx=112`. Windows and Linux use the full
tile. The macOS icons (`soundcraft.icns`, `soundcraft-macos-512.png`) sit on Apple's grid: an
824/1024 body with a transparent margin.

## Provenance and licence

Drawn from scratch as hand-placed SVG shapes by the Negative Harmony contributors; no source image was
traced or copied. MIT OR Apache-2.0, like the code (see `ATTRIBUTION.md`).

## Files

| File | What it is |
|---|---|
| `icon.svg` | The canonical vector |
| `soundcraft-1024.png` | 1024 px render |
| `soundcraft-macos-512.png` | Runtime window/Dock icon on macOS (Apple grid margin) |
| `soundcraft.icns` | macOS bundle icon |
| `soundcraft.ico` | Windows icon (16–256 px), embedded in `soundcraft.exe` and used by the MSI |
| `hicolor/<size>x<size>/apps/ai.storyteller.soundcraft.png` | Linux/FreeBSD icon theme, 16–512 px, plus `scalable/` |

Regenerate everything with `packaging/icons.sh` (needs `resvg`, and `iconutil` on macOS for the
`.icns`). The current set was rendered with `rsvg-convert`, ImageMagick and a small PNG-to-icns packer
(`ic07`-`ic14`); the Nightly badge is appended to `icon.svg` before rendering.
