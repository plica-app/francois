// Pure geometry/colour decisions for the app-icon tile — the "Graphite &
// Signal" mark (Figma App bar 126:158, "Logo") on a graphite tile. No I/O
// lives here so it can be unit-tested; raster.mjs turns this into pixels and
// render-icon.mjs is the side of the pair that writes a file.
//
// The mark is the one src/ui/Logo.tsx draws in the app bar: three left-aligned
// bars that shorten and fade top to bottom, a stack of sessions settling. The
// fractions below are that file's, from the 20px Figma drawing — keep the two
// in step. The tile is new with the icon: the in-app mark sits on the app bar,
// an icon needs a ground of its own, so it takes the roster's graphite
// (`--bg-rail`) with a hairline in `--line-default`'s tone.

export const TILE_FILL = '#111215';
export const TILE_BORDER = '#292a2d';
/** `--text-primary` (dark theme) — the only tone the mark has; the fade is opacity. */
export const BAR_COLOR = '#eceae5';
export const BAR_OPACITY = [1, 0.7, 0.4];

/** A 104px tile with a 22px corner radius and a 1px border. */
export const TILE_RADIUS_FRACTION = 22 / 104;
export const TILE_BORDER_FRACTION = 1 / 104;

/** The mark's 20-unit box as a fraction of the tile; the bars fill its middle 72.5%. */
export const MARK_BOX_FRACTION = 0.66;

/** Fractions of the mark's box (mirrors `logoGeometry` in src/ui/Logo.tsx). */
const BAR_LEFT = 2.7 / 20;
const BAR_HEIGHT = 3.6 / 20;
const BAR_WIDTHS = [14.5 / 20, 10.9 / 20, 7.3 / 20];
const BAR_TOPS = [2.7 / 20, 8.2 / 20, 13.6 / 20];
const BAR_RADIUS = 1 / 20;

/**
 * Full icon geometry for a square tile of side `size`: the rounded tile
 * (fill + inset border) and the three bars, the mark's box centred.
 */
export function computeIconGeometry(size) {
  const radius = size * TILE_RADIUS_FRACTION;
  const borderWidth = size * TILE_BORDER_FRACTION;

  const box = size * MARK_BOX_FRACTION;
  const origin = (size - box) / 2;

  const bars = BAR_WIDTHS.map((widthFraction, i) => ({
    x: origin + BAR_LEFT * box,
    y: origin + BAR_TOPS[i] * box,
    width: widthFraction * box,
    height: BAR_HEIGHT * box,
    radius: BAR_RADIUS * box,
    color: BAR_COLOR,
    opacity: BAR_OPACITY[i],
  }));

  return {
    size,
    tile: { x: 0, y: 0, width: size, height: size, radius, fill: TILE_FILL, borderColor: TILE_BORDER, borderWidth },
    bars,
  };
}
