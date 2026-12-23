import { describe, expect, it } from 'vitest';
import { BAR_COLOR, BAR_OPACITY, computeIconGeometry, TILE_BORDER, TILE_FILL } from './geometry.mjs';

describe('computeIconGeometry', () => {
  it('sizes the tile to fill the requested square exactly, with a radius ~21% of it', () => {
    const geo = computeIconGeometry(104);
    expect(geo.tile).toMatchObject({ x: 0, y: 0, width: 104, height: 104, fill: TILE_FILL, borderColor: TILE_BORDER });
    expect(geo.tile.radius).toBeCloseTo(22, 5);
    expect(geo.tile.borderWidth).toBeCloseTo(1, 5);
  });

  it('draws the app-bar mark: three left-aligned bars that shorten top to bottom', () => {
    // At a 20px box these are src/ui/Logo.tsx's own numbers.
    const geo = computeIconGeometry(20 / 0.66);
    const origin = (geo.size - 20) / 2;
    expect(geo.bars).toHaveLength(3);
    for (const bar of geo.bars) {
      expect(bar.x - origin).toBeCloseTo(2.7, 6);
      expect(bar.height).toBeCloseTo(3.6, 6);
      expect(bar.radius).toBeCloseTo(1, 6);
    }
    expect(geo.bars.map((b) => b.width)).toEqual([
      expect.closeTo(14.5, 6),
      expect.closeTo(10.9, 6),
      expect.closeTo(7.3, 6),
    ]);
    expect(geo.bars.map((b) => b.y - origin)).toEqual([
      expect.closeTo(2.7, 6),
      expect.closeTo(8.2, 6),
      expect.closeTo(13.6, 6),
    ]);
  });

  it('centres the mark in the tile', () => {
    const geo = computeIconGeometry(1024);
    const left = geo.bars[0].x;
    const right = geo.bars[0].x + geo.bars[0].width;
    const top = geo.bars[0].y;
    const bottom = geo.bars[2].y + geo.bars[2].height;
    // The drawing sits 0.1 unit up and left in its 20-unit box (2.7 before, 2.8 after).
    expect(Math.abs(left - (1024 - right))).toBeLessThan(1024 * 0.01);
    expect(Math.abs(top - (1024 - bottom))).toBeLessThan(1024 * 0.01);
  });

  it('has one tone, and fades by opacity alone', () => {
    const geo = computeIconGeometry(1024);
    expect(geo.bars.map((b) => b.color)).toEqual([BAR_COLOR, BAR_COLOR, BAR_COLOR]);
    expect(geo.bars.map((b) => b.opacity)).toEqual(BAR_OPACITY);
    expect(BAR_OPACITY).toEqual([1, 0.7, 0.4]);
  });

  it('scales linearly with size', () => {
    const small = computeIconGeometry(104);
    const big = computeIconGeometry(1040);
    expect(big.tile.radius).toBeCloseTo(small.tile.radius * 10, 5);
    expect(big.bars[0].width).toBeCloseTo(small.bars[0].width * 10, 5);
    expect(big.bars[2].y).toBeCloseTo(small.bars[2].y * 10, 5);
  });
});
