export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export interface Palette {
  bg: Rgb;
  blobs: Rgb[];
  accents: Rgb[];
}

function hex(value: string): Rgb {
  const n = Number.parseInt(value.slice(1), 16);
  return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 };
}

function makePalette(bg: string, blobs: string[], accents: string[]): Palette {
  return { bg: hex(bg), blobs: blobs.map(hex), accents: accents.map(hex) };
}

export const PALETTES: Palette[] = [
  makePalette(
    '#190d3d',
    ['#6f58ff', '#ff5d8f', '#19c8b0'],
    ['#ff8066', '#ffd166', '#8b7bff', '#2fe0c0', '#ff9cc2', '#fff3df'],
  ),
  makePalette(
    '#052a3a',
    ['#00a6a6', '#3d7bff', '#ffb703'],
    ['#3ee0cb', '#ffd166', '#ff7d8a', '#7eb6ff', '#f9f5e7', '#a8ef6b'],
  ),
  makePalette(
    '#0f2a22',
    ['#1fa36b', '#b8d63a', '#ff8a5b'],
    ['#ffd166', '#ff7f66', '#7be0a3', '#f4f1de', '#b388ff', '#ff9cc2'],
  ),
  makePalette(
    '#2a0e36',
    ['#ff4d8d', '#8e5bff', '#3fc8ff'],
    ['#ff8fb8', '#ffd166', '#66e0ff', '#c8a6ff', '#fff4e6', '#7df7b5'],
  ),
  makePalette(
    '#0a1740',
    ['#2f6bff', '#00d2ff', '#ff8a5b'],
    ['#7fb2ff', '#ffd166', '#ff846e', '#4de8d0', '#f6f1ff', '#ff9cc2'],
  ),
  makePalette(
    '#24133d',
    ['#ff7a59', '#ffc857', '#5b8cff'],
    ['#ff9a80', '#ffe08a', '#86b6ff', '#ffb3d1', '#7fe6cc', '#fff4e6'],
  ),
];

export function clonePalette(palette: Palette): Palette {
  return {
    bg: { ...palette.bg },
    blobs: palette.blobs.map((color) => ({ ...color })),
    accents: palette.accents.map((color) => ({ ...color })),
  };
}

function approach(current: Rgb, target: Rgb, t: number): void {
  current.r += (target.r - current.r) * t;
  current.g += (target.g - current.g) * t;
  current.b += (target.b - current.b) * t;
}

export function approachPalette(live: Palette, target: Palette, t: number): void {
  approach(live.bg, target.bg, t);
  live.blobs.forEach((color, index) => approach(color, target.blobs[index], t));
  live.accents.forEach((color, index) => approach(color, target.accents[index], t));
}

export function css(color: Rgb, alpha = 1): string {
  return `rgba(${Math.round(color.r)}, ${Math.round(color.g)}, ${Math.round(color.b)}, ${alpha})`;
}

export function shade(color: Rgb, factor: number): Rgb {
  return { r: color.r * factor, g: color.g * factor, b: color.b * factor };
}
