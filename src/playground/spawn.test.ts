import { describe, expect, it } from 'vitest';
import { RING_EDGES, pickKeyPosition, pickRing, type SpawnCircle } from './spawn';

function seeded(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

describe('pickRing', () => {
  it('usa tutte e quattro le fasce con una preferenza dolce per il centro', () => {
    const random = seeded(7);
    const counts = [0, 0, 0, 0];
    const samples = 4000;
    for (let i = 0; i < samples; i++) counts[pickRing(random)]++;
    expect(counts.every((count) => count > samples * 0.07)).toBe(true);
    expect(counts[0]).toBeGreaterThan(counts[1]);
    expect(counts[1]).toBeGreaterThan(counts[2]);
    expect(counts[2]).toBeGreaterThan(counts[3]);
    expect(counts[0]).toBeLessThan(samples * 0.5);
  });
});

describe('pickKeyPosition', () => {
  it('spawna dentro lo schermo con il margine del pop', () => {
    const random = seeded(11);
    const width = 1920;
    const height = 1080;
    const radius = 80;
    for (let i = 0; i < 1000; i++) {
      const point = pickKeyPosition({ width, height, radius, random });
      expect(point.x).toBeGreaterThanOrEqual(leftMargin(radius));
      expect(point.x).toBeLessThanOrEqual(width - leftMargin(radius));
      expect(point.y).toBeGreaterThanOrEqual(leftMargin(radius));
      expect(point.y).toBeLessThanOrEqual(height - leftMargin(radius));
    }
  });

  it('copre tutte le fasce concentriche', () => {
    const random = seeded(23);
    const width = 1920;
    const height = 1080;
    const maxRadius = Math.hypot(width / 2, height / 2);
    const seen = new Set<number>();
    for (let i = 0; i < 2000; i++) {
      const point = pickKeyPosition({ width, height, radius: 20, random });
      const dist = Math.hypot(point.x - width / 2, point.y - height / 2) / maxRadius;
      const ring = RING_EDGES.findIndex((edge) => dist <= edge);
      if (ring >= 0) seen.add(ring);
    }
    expect([...seen].sort()).toEqual([0, 1, 2, 3]);
  });

  it('evita i pop ancora visibili quando c e spazio', () => {
    const random = seeded(31);
    const width = 1920;
    const height = 1080;
    const radius = 70;
    const occupied: SpawnCircle[] = [];
    for (let i = 0; i < 12; i++) {
      const point = pickKeyPosition({ width, height, radius, occupied, random });
      for (const other of occupied) {
        expect(Math.hypot(point.x - other.x, point.y - other.y)).toBeGreaterThan(radius + other.radius);
      }
      occupied.push({ x: point.x, y: point.y, radius });
    }
  });
});

function leftMargin(radius: number): number {
  return radius * 1.25;
}
