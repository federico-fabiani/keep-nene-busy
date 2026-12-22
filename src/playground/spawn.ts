export interface SpawnPoint {
  x: number;
  y: number;
}

export interface SpawnCircle {
  x: number;
  y: number;
  radius: number;
}

export interface SpawnOptions {
  width: number;
  height: number;
  radius: number;
  occupied?: readonly SpawnCircle[];
  random?: () => number;
}

/** Quattro fasce concentriche, in frazioni del raggio fino all'angolo dello schermo. */
export const RING_EDGES = [0.25, 0.5, 0.75, 1] as const;
const RING_BIAS = 2;
const RING_ATTEMPTS = 4;
const POINT_ATTEMPTS = 12;
const TAU = Math.PI * 2;

function gaussian(random: () => number): number {
  const sum = random() + random() + random() + random();
  return (sum - 2) * Math.sqrt(3);
}

/** Sceglie la fascia con una gaussiana dolce: il centro pesa un po' di più, senza schiacciare le altre. */
export function pickRing(random: () => number = Math.random): number {
  return Math.min(RING_EDGES.length - 1, Math.floor(Math.abs(gaussian(random)) * RING_BIAS));
}

function overlaps(x: number, y: number, radius: number, occupied: readonly SpawnCircle[]): boolean {
  for (const other of occupied) {
    const dx = x - other.x;
    const dy = y - other.y;
    const limit = radius + other.radius + radius * 0.12;
    if (dx * dx + dy * dy < limit * limit) return true;
  }
  return false;
}

/**
 * Posizione del pop di un tasto: prima la fascia concentrica (gaussiana dolce),
 * poi un punto uniforme dentro la fascia, evitando i pop ancora visibili.
 */
export function pickKeyPosition({
  width,
  height,
  radius,
  occupied = [],
  random = Math.random,
}: SpawnOptions): SpawnPoint {
  const maxRadius = Math.hypot(width / 2, height / 2);
  const margin = radius * 1.25;
  const left = Math.min(margin, width / 2);
  const right = Math.max(width - margin, width / 2);
  const top = Math.min(margin, height / 2);
  const bottom = Math.max(height - margin, height / 2);

  for (let ringAttempt = 0; ringAttempt < RING_ATTEMPTS; ringAttempt++) {
    const ring = pickRing(random);
    const inner = ring === 0 ? 0 : RING_EDGES[ring - 1] * maxRadius;
    const outer = RING_EDGES[ring] * maxRadius;
    // Campionamento uniforme per area nell'anello.
    const minSq = inner * inner;
    const dist = Math.sqrt(minSq + random() * (outer * outer - minSq));
    for (let pointAttempt = 0; pointAttempt < POINT_ATTEMPTS; pointAttempt++) {
      const angle = random() * TAU;
      const x = width / 2 + Math.cos(angle) * dist;
      const y = height / 2 + Math.sin(angle) * dist;
      if (x < left || x > right || y < top || y > bottom) continue;
      if (overlaps(x, y, radius, occupied)) continue;
      return { x, y };
    }
  }

  for (let attempt = 0; attempt < POINT_ATTEMPTS; attempt++) {
    const x = left + random() * (right - left);
    const y = top + random() * (bottom - top);
    if (overlaps(x, y, radius, occupied)) continue;
    return { x, y };
  }
  return {
    x: left + random() * (right - left),
    y: top + random() * (bottom - top),
  };
}
