import { drawShape, type Shape } from './draw';
import { keyGlyph, type PlaygroundBatch } from './input';
import { pickKeyPosition } from './spawn';
import {
  createSoundState,
  reactToSound,
  SOUND_GATE,
  type SoundFrame,
  type SoundState,
} from './sound';
import {
  PALETTES,
  approachPalette,
  clonePalette,
  css,
  shade,
  type Palette,
  type Rgb,
} from './palettes';

export interface PlaygroundEngine {
  push(batch: PlaygroundBatch): void;
  pushSound(frame: SoundFrame): void;
  destroy(): void;
}

const TAU = Math.PI * 2;
const TRAIL_LIFE = 2.2;
const TRAIL_STEP = 6;
const MAX_TRAIL_POINTS = 360;
const MAX_PARTICLES = 520;
const MAX_BUBBLES = 24;
const MAX_SOUND_RIPPLES = 12;
const INK = '#1c1838';
const BURST_SHAPES: Shape[] = [
  'dash',
  'dash',
  'dash',
  'dash',
  'dot',
  'star',
  'triangle',
  'ring',
  'flower',
  'squiggle',
];
const SPARK_SHAPES: Shape[] = ['dot', 'dot', 'dash', 'star'];
const WHEEL_SHAPES: Shape[] = ['dash', 'dash', 'dash', 'squiggle', 'dot', 'star'];
const CLICK_GLYPHS = ['✺', '★', '♥', '✿', '●'];
const AMBIENT_SHAPES: Shape[] = [
  'dash',
  'ring',
  'star',
  'squiggle',
  'flower',
  'dot',
  'dash',
  'triangle',
  'ring',
  'star',
  'dash',
  'flower',
  'squiggle',
  'dot',
  'dash',
  'star',
];

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  rotation: number;
  spin: number;
  life: number;
  ttl: number;
  gravity: number;
  drag: number;
  color: Rgb;
  shape: Shape;
}

interface Bubble {
  x: number;
  y: number;
  glyph: string;
  color: Rgb;
  ring: Rgb;
  born: number;
  ttl: number;
  size: number;
  rotation: number;
  shape: number;
}

interface Ripple {
  x: number;
  y: number;
  born: number;
  ttl: number;
  from: number;
  to: number;
  width: number;
  color: Rgb;
}

interface SoundRipple {
  x: number;
  y: number;
  born: number;
  ttl: number;
  from: number;
  to: number;
  width: number;
  color: Rgb;
}

interface TrailPoint {
  x: number;
  y: number;
  t: number;
}

interface Doodle {
  nx: number;
  ny: number;
  size: number;
  shape: Shape;
  colorIndex: number;
  phase: number;
  speed: number;
  drift: number;
  rotation: number;
  spin: number;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), Math.max(min, max));
}

function random(min: number, max: number): number {
  return min + Math.random() * (max - min);
}

function pick<T>(items: T[]): T {
  return items[Math.floor(Math.random() * items.length)];
}

function easeOutBack(t: number): number {
  const c1 = 1.70158;
  const c3 = c1 + 1;
  return 1 + c3 * (t - 1) ** 3 + c1 * (t - 1) ** 2;
}

function traceBubble(
  context: CanvasRenderingContext2D,
  shape: number,
  cx: number,
  cy: number,
  radius: number,
): void {
  context.beginPath();
  if (shape === 1) {
    context.roundRect(
      cx - radius * 0.9,
      cy - radius * 0.9,
      radius * 1.8,
      radius * 1.8,
      radius * 0.5,
    );
  } else {
    context.arc(cx, cy, radius, 0, TAU);
  }
}

export function createPlayground(canvas: HTMLCanvasElement): PlaygroundEngine {
  const maybeCtx = canvas.getContext('2d', { alpha: false });
  const bgCanvas = document.createElement('canvas');
  const maybeBgCtx = bgCanvas.getContext('2d', { alpha: false });
  if (!maybeCtx || !maybeBgCtx) throw new Error('Canvas 2D non disponibile.');
  const ctx: CanvasRenderingContext2D = maybeCtx;
  const bgCtx: CanvasRenderingContext2D = maybeBgCtx;
  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');

  let width = 0;
  let height = 0;
  let dpr = 0;
  let bgWidth = 0;
  let bgHeight = 0;
  let unit = 1;

  let paletteIndex = 0;
  const livePalette: Palette = clonePalette(PALETTES[0]);
  let targetPalette = PALETTES[0];
  let energy = 0.35;
  let flash = 0;
  let flashColor: Rgb = livePalette.accents[0];
  let flashX = 0;
  let flashY = 0;

  let time = 0;
  let lastFrame = performance.now() / 1000;
  let raf = 0;
  let disposed = false;

  let pointerSeen = false;
  let pointerPx = 0;
  let pointerPy = 0;
  let trail: TrailPoint[] = [];
  let sparkDistance = 0;

  let particles: Particle[] = [];
  let bubbles: Bubble[] = [];
  let ripples: Ripple[] = [];
  let soundRipples: SoundRipple[] = [];
  let sound: SoundState = createSoundState();
  let soundEnergy = 0;
  let lastSoundAt = -1;
  let glyphCount = 0;
  let lastWheelAt = -1;
  let lastPaletteAt = -1;
  const lastKeyAt = new Map<number, number>();

  const doodles: Doodle[] = Array.from({ length: 16 }, (_, index) => ({
    nx: random(0.04, 0.96),
    ny: random(0.07, 0.93),
    size: random(16, 40),
    shape: AMBIENT_SHAPES[index % AMBIENT_SHAPES.length],
    colorIndex: index % 6,
    phase: random(0, TAU),
    speed: random(0.12, 0.34),
    drift: random(0.02, 0.065),
    rotation: random(0, TAU),
    spin: random(-0.22, 0.22),
  }));

  function resize(): void {
    const nextWidth = Math.max(1, Math.round(canvas.clientWidth));
    const nextHeight = Math.max(1, Math.round(canvas.clientHeight));
    const nextDpr = Math.min(window.devicePixelRatio || 1, 2);
    if (nextWidth === width && nextHeight === height && nextDpr === dpr) return;

    width = nextWidth;
    height = nextHeight;
    dpr = nextDpr;
    unit = clamp(Math.min(width, height) / 760, 0.8, 1.55);
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(height * dpr);
    // Il canvas lavora in pixel CSS: il fattore DPR resta nel transform del contesto.
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.imageSmoothingEnabled = true;

    bgWidth = clamp(Math.round(width / 4), 160, 440);
    bgHeight = clamp(Math.round((bgWidth * height) / width), 96, 440);
    bgCanvas.width = bgWidth;
    bgCanvas.height = bgHeight;

    trail = [];
    sparkDistance = 0;
    pointerSeen = false;
  }

  function pickAccent(): Rgb {
    return livePalette.accents[Math.floor(Math.random() * livePalette.accents.length)];
  }

  function cyclePalette(): void {
    paletteIndex = (paletteIndex + 1) % PALETTES.length;
    targetPalette = PALETTES[paletteIndex];
  }

  function addParticle(particle: Particle): void {
    if (particles.length >= MAX_PARTICLES) particles.shift();
    particles.push(particle);
  }

  function addBubble(bubble: Bubble): void {
    if (bubbles.length >= MAX_BUBBLES) bubbles.shift();
    bubbles.push(bubble);
  }

  function addRipple(ripple: Ripple): void {
    if (ripples.length >= 28) ripples.shift();
    ripples.push(ripple);
  }

  function burst(x: number, y: number, count: number, power: number): void {
    for (let i = 0; i < count; i++) {
      const angle = random(0, TAU);
      const speed = random(160, 620) * power * unit;
      const shape = pick(BURST_SHAPES);
      const size = random(6.5, 15) * unit * (shape === 'dot' ? 0.8 : 1);
      addParticle({
        x: x + random(-10, 10) * unit,
        y: y + random(-10, 10) * unit,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed - random(30, 150) * power * unit,
        size,
        rotation: random(0, TAU),
        spin: random(-7, 7),
        life: 0,
        ttl: random(0.9, 1.75),
        gravity: random(360, 620) * unit,
        drag: random(1.2, 2.3),
        color: pickAccent(),
        shape,
      });
    }
  }

  function streamers(x: number, y: number, count: number): void {
    for (let i = 0; i < count; i++) {
      const angle = random(0, TAU);
      const speed = random(720, 1080) * unit;
      addParticle({
        x,
        y,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        size: random(9, 14) * unit,
        rotation: angle,
        spin: random(-3, 3),
        life: 0,
        ttl: random(0.55, 0.9),
        gravity: 90 * unit,
        drag: 1.7,
        color: pickAccent(),
        shape: 'dash',
      });
    }
  }

  function initPointer(x: number, y: number, now: number): void {
    pointerSeen = true;
    pointerPx = x;
    pointerPy = y;
    trail = [{ x, y, t: now }];
    sparkDistance = 0;
  }

  function movePointer(x: number, y: number, now: number): void {
    const distance = Math.hypot(x - pointerPx, y - pointerPy);
    if (distance < 0.01) return;
    pointerPx = x;
    pointerPy = y;

    const lastPoint = trail[trail.length - 1];
    if (!lastPoint || Math.hypot(x - lastPoint.x, y - lastPoint.y) >= TRAIL_STEP * unit) {
      trail.push({ x, y, t: now });
      if (trail.length > MAX_TRAIL_POINTS) trail.splice(0, trail.length - MAX_TRAIL_POINTS);
    }

    sparkDistance += distance;
    const step = 22 * unit;
    while (sparkDistance > step) {
      sparkDistance -= step;
      addParticle({
        x: x + random(-5, 5) * unit,
        y: y + random(-5, 5) * unit,
        vx: random(-35, 35) * unit,
        vy: random(20, 90) * unit,
        size: random(3, 6.5) * unit,
        rotation: random(0, TAU),
        spin: random(-5, 5),
        life: 0,
        ttl: random(0.55, 1.05),
        gravity: 60 * unit,
        drag: 1.8,
        color: pickAccent(),
        shape: pick(SPARK_SHAPES),
      });
    }
  }

  /** Il puntatore del gioco segue direttamente il cursore reale. */
  function followMoves(moves: [number, number][], now: number): void {
    for (const [nx, ny] of moves) {
      const x = clamp(nx, 0, 1) * width;
      const y = clamp(ny, 0, 1) * height;
      if (!pointerSeen) initPointer(x, y, now);
      else movePointer(x, y, now);
    }
  }

  function handleKey(vk: number, repeat: boolean, now: number): void {
    if (repeat && now - (lastKeyAt.get(vk) ?? -1) < 0.055) return;
    lastKeyAt.set(vk, now);

    const glyph = keyGlyph(vk);
    const baseSize = random(54, 66) * unit * (glyph.length > 1 ? 0.88 : 1);
    const size = repeat ? baseSize * 0.8 : baseSize;
    const { x, y } = pickKeyPosition({
      width,
      height,
      radius: size,
      occupied: bubbles.map((bubble) => ({ x: bubble.x, y: bubble.y, radius: bubble.size })),
    });
    const color = pickAccent();
    const ring = pickAccent();

    addBubble({
      x,
      y,
      glyph,
      color,
      ring,
      born: now,
      ttl: repeat ? 1.2 : 1.65,
      size,
      rotation: random(-0.16, 0.16),
      shape: glyphCount++ % 3,
    });
    addRipple({
      x,
      y,
      born: now,
      ttl: 0.62,
      from: size * 0.5,
      to: size * 2.2,
      width: 7 * unit,
      color: ring,
    });
    burst(x, y, repeat ? 5 : 15, repeat ? 0.7 : 1);
    streamers(x, y, repeat ? 1 : 3);

    energy = Math.min(1.5, energy + (repeat ? 0.1 : 0.34));
    flash = Math.min(0.14, flash + (repeat ? 0.015 : 0.05));
    flashColor = color;
    flashX = x;
    flashY = y;

    if (!repeat && now - lastPaletteAt > 0.09) {
      lastPaletteAt = now;
      cyclePalette();
    }
  }

  function handleClick(nx: number, ny: number, now: number): void {
    if (!pointerSeen) initPointer(clamp(nx, 0, 1) * width, clamp(ny, 0, 1) * height, now);
    const x = pointerPx;
    const y = pointerPy;
    const size = random(66, 78) * unit;
    const bx = clamp(x, size * 1.1, width - size * 1.1);
    const by = clamp(y, size * 1.3, height - size * 1.1);
    const color = pickAccent();
    const ring = pickAccent();

    addBubble({
      x: bx,
      y: by,
      glyph: pick(CLICK_GLYPHS),
      color,
      ring,
      born: now,
      ttl: 1.55,
      size,
      rotation: random(-0.2, 0.2),
      shape: glyphCount++ % 2,
    });
    addRipple({
      x,
      y,
      born: now,
      ttl: 0.72,
      from: 16 * unit,
      to: 200 * unit,
      width: 10 * unit,
      color: ring,
    });
    addRipple({
      x,
      y,
      born: now,
      ttl: 1.02,
      from: 10 * unit,
      to: 150 * unit,
      width: 5 * unit,
      color: pickAccent(),
    });
    burst(x, y, 26, 1.15);
    streamers(x, y, 4);

    energy = Math.min(1.6, energy + 0.48);
    flash = Math.min(0.16, flash + 0.06);
    flashColor = color;
    flashX = x;
    flashY = y;
    cyclePalette();
  }

  function handleWheel(nx: number, ny: number, delta: number, horizontal: boolean, now: number): void {
    if (!pointerSeen) initPointer(clamp(nx, 0, 1) * width, clamp(ny, 0, 1) * height, now);
    if (now - lastWheelAt < 0.03) return;
    lastWheelAt = now;

    const steps = clamp(delta / 120, -3, 3);
    const direction = horizontal
      ? steps >= 0
        ? 0
        : Math.PI
      : steps >= 0
        ? Math.PI / 2
        : -Math.PI / 2;
    const count = clamp(Math.round(Math.abs(steps) * 4), 3, 10);
    const speedBoost = Math.max(0.7, Math.abs(steps) / 2 + 0.4);

    for (let i = 0; i < count; i++) {
      const angle = direction + random(-0.55, 0.55);
      const speed = random(320, 720) * speedBoost * unit;
      const shape = pick(WHEEL_SHAPES);
      addParticle({
        x: pointerPx + random(-14, 14) * unit,
        y: pointerPy + random(-14, 14) * unit,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed,
        size: random(8, 14) * unit,
        rotation: angle,
        spin: random(-5, 5),
        life: 0,
        ttl: random(0.7, 1.25),
        gravity: 160 * unit,
        drag: 1.6,
        color: pickAccent(),
        shape,
      });
    }

    addRipple({
      x: pointerPx,
      y: pointerPy,
      born: now,
      ttl: 0.72,
      from: 14 * unit,
      to: (130 + 30 * Math.abs(steps)) * unit,
      width: 6 * unit,
      color: pickAccent(),
    });
    energy = Math.min(1.5, energy + 0.22);
    flash = Math.min(0.12, flash + 0.025);
    flashColor = pickAccent();
    flashX = pointerPx;
    flashY = pointerPy;
  }

  function push(batch: PlaygroundBatch): void {
    if (disposed || width === 0) return;
    const now = performance.now() / 1000;

    if (batch.moves.length > 0) followMoves(batch.moves, now);
    for (const [nx, ny] of batch.clicks) handleClick(nx, ny, now);
    for (const [nx, ny, delta, horizontal] of batch.wheels) {
      handleWheel(nx, ny, delta, horizontal !== 0, now);
    }
    for (const key of batch.keys) handleKey(key.vk, key.repeat, now);
  }

  function addSoundRipple(ripple: SoundRipple): void {
    if (soundRipples.length >= MAX_SOUND_RIPPLES) soundRipples.shift();
    soundRipples.push(ripple);
  }

  function spawnSoundRipple(
    now: number,
    kind: 'bass' | 'voice',
    level: number,
    energyLevel: number,
  ): void {
    const span = Math.min(width, height);
    const strength = clamp(level, 0, 1);
    const x = random(0.12, 0.88) * width;
    const y = random(0.14, 0.86) * height;
    if (kind === 'bass') {
      const far = span * (0.28 + strength * 0.24) * (0.75 + clamp(energyLevel, 0, 1) * 0.25);
      addSoundRipple({
        x,
        y,
        born: now,
        ttl: random(1.5, 2.1),
        from: 18 * unit,
        to: far,
        width: 12 * unit,
        color: pickAccent(),
      });
      addSoundRipple({
        x,
        y,
        born: now + 0.09,
        ttl: random(1.2, 1.7),
        from: 10 * unit,
        to: far * 0.72,
        width: 6 * unit,
        color: pickAccent(),
      });
      return;
    }
    addSoundRipple({
      x,
      y,
      born: now,
      ttl: random(0.95, 1.35),
      from: 10 * unit,
      to: span * (0.14 + strength * 0.16),
      width: 7 * unit,
      color: pickAccent(),
    });
    addSoundRipple({
      x: x + random(-18, 18) * unit,
      y: y + random(-18, 18) * unit,
      born: now + 0.07,
      ttl: random(0.8, 1.1),
      from: 6 * unit,
      to: span * (0.1 + strength * 0.1),
      width: 4 * unit,
      color: pickAccent(),
    });
  }

  function pushSound(frame: SoundFrame): void {
    if (disposed || width === 0) return;
    const now = performance.now() / 1000;
    const dt = lastSoundAt < 0 ? 1 / 30 : clamp(now - lastSoundAt, 0.001, 0.25);
    lastSoundAt = now;
    const reaction = reactToSound(sound, frame, now, dt, SOUND_GATE);
    sound = reaction;
    if (reaction.hitBass) spawnSoundRipple(now, 'bass', reaction.bass, reaction.energy);
    if (reaction.hitVoice) spawnSoundRipple(now, 'voice', reaction.voice, reaction.energy);
  }

  function drawBackground(): void {
    const background = livePalette.bg;
    const gradient = bgCtx.createLinearGradient(0, 0, bgWidth, bgHeight);
    gradient.addColorStop(0, css(background));
    gradient.addColorStop(1, css(shade(background, 0.62)));
    bgCtx.globalCompositeOperation = 'source-over';
    bgCtx.globalAlpha = 1;
    bgCtx.fillStyle = gradient;
    bgCtx.fillRect(0, 0, bgWidth, bgHeight);

    const swell = 1 + energy * 0.16 + soundEnergy * 0.1;
    const span = Math.max(bgWidth, bgHeight);
    const ambientTime = reducedMotion.matches ? 0 : time;
    bgCtx.globalCompositeOperation = 'lighter';
    for (let i = 0; i < 3; i++) {
      const phase = ambientTime * (0.1 + i * 0.03) + i * 2.1;
      const cx = bgWidth * (0.5 + 0.38 * Math.sin(phase + i * 1.3));
      const cy = bgHeight * (0.5 + 0.34 * Math.cos(phase * 0.8 + i * 1.7));
      const radius = span * (0.46 + i * 0.05) * swell;
      const blob = bgCtx.createRadialGradient(cx, cy, 0, cx, cy, radius);
      blob.addColorStop(0, css(livePalette.blobs[i], 0.5));
      blob.addColorStop(0.5, css(livePalette.blobs[i], 0.18));
      blob.addColorStop(1, css(livePalette.blobs[i], 0));
      bgCtx.fillStyle = blob;
      bgCtx.fillRect(0, 0, bgWidth, bgHeight);
    }
    bgCtx.globalCompositeOperation = 'source-over';

    ctx.globalCompositeOperation = 'source-over';
    ctx.globalAlpha = 1;
    ctx.drawImage(bgCanvas, 0, 0, width, height);
  }

  function drawAmbient(): void {
    const still = reducedMotion.matches;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (const doodle of doodles) {
      const driftX = still ? 0 : Math.sin(time * doodle.speed + doodle.phase) * doodle.drift;
      const driftY = still
        ? 0
        : Math.cos(time * doodle.speed * 0.82 + doodle.phase * 1.7) * doodle.drift * 0.85;
      const x = (doodle.nx + driftX) * width;
      const y = (doodle.ny + driftY) * height;
      const pulse = still ? 0.5 : 0.5 + 0.5 * Math.sin(time * 0.9 + doodle.phase);
      const alpha = 0.1 + pulse * 0.07 + energy * 0.11 + soundEnergy * 0.09;
      drawShape(
        ctx,
        doodle.shape,
        x,
        y,
        doodle.size * unit * (1 + energy * 0.1 + soundEnergy * 0.08),
        still ? doodle.rotation : doodle.rotation + time * doodle.spin,
        livePalette.accents[doodle.colorIndex],
        alpha,
      );
    }
    ctx.restore();
  }

  function drawPointer(): void {
    if (!pointerSeen) return;
    const color = livePalette.accents[Math.floor(time * 1.4) % livePalette.accents.length];
    const radius = (38 + (reducedMotion.matches ? 0 : 6 * Math.sin(time * 5))) * unit;

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    const glow = ctx.createRadialGradient(pointerPx, pointerPy, 0, pointerPx, pointerPy, radius);
    glow.addColorStop(0, css(color, 0.55));
    glow.addColorStop(0.55, css(color, 0.18));
    glow.addColorStop(1, css(color, 0));
    ctx.fillStyle = glow;
    ctx.beginPath();
    ctx.arc(pointerPx, pointerPy, radius, 0, TAU);
    ctx.fill();
    ctx.restore();

    ctx.save();
    ctx.fillStyle = 'rgba(255, 250, 240, 0.94)';
    ctx.beginPath();
    ctx.arc(pointerPx, pointerPy, 5.5 * unit, 0, TAU);
    ctx.fill();
    ctx.restore();
  }

  function drawRipples(now: number): void {
    if (ripples.length === 0) return;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (let i = ripples.length - 1; i >= 0; i--) {
      const ripple = ripples[i];
      const progress = (now - ripple.born) / ripple.ttl;
      if (progress >= 1) {
        ripples.splice(i, 1);
        continue;
      }
      if (progress < 0) continue;
      const eased = 1 - (1 - progress) ** 3;
      const radius = ripple.from + (ripple.to - ripple.from) * eased;
      ctx.globalAlpha = (1 - progress) ** 1.7 * 0.9;
      ctx.strokeStyle = css(ripple.color);
      ctx.lineWidth = Math.max(1.5, ripple.width * (1 - progress));
      ctx.beginPath();
      ctx.arc(ripple.x, ripple.y, radius, 0, TAU);
      ctx.stroke();
    }
    ctx.restore();
  }

  function drawSoundRipples(now: number): void {
    if (soundRipples.length === 0) return;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    for (let i = soundRipples.length - 1; i >= 0; i--) {
      const ripple = soundRipples[i];
      const progress = (now - ripple.born) / ripple.ttl;
      if (progress >= 1) {
        soundRipples.splice(i, 1);
        continue;
      }
      if (progress < 0) continue;
      const eased = 1 - (1 - progress) ** 2.2;
      const radius = ripple.from + (ripple.to - ripple.from) * eased;
      ctx.globalAlpha = (1 - progress) ** 1.9 * 0.34;
      ctx.strokeStyle = css(ripple.color);
      ctx.lineWidth = Math.max(1.5, ripple.width * (1 - progress) * 0.8);
      ctx.beginPath();
      ctx.arc(ripple.x, ripple.y, radius, 0, TAU);
      ctx.stroke();
    }
    ctx.restore();
  }

  function drawTrail(now: number): void {
    while (trail.length > 0 && now - trail[0].t > TRAIL_LIFE) trail.shift();
    if (trail.length < 2) return;

    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    const accents = livePalette.accents;
    const shift = Math.floor(time * 2.4);

    const strokePiece = (
      x1: number,
      y1: number,
      cx: number,
      cy: number,
      x2: number,
      y2: number,
      at: number,
      colorIndex: number,
    ) => {
      const life = clamp(1 - (now - at) / TRAIL_LIFE, 0, 1);
      if (life <= 0.002) return;
      for (let pass = 0; pass < 2; pass++) {
        ctx.strokeStyle = css(
          accents[(colorIndex + shift) % accents.length],
          life * (pass === 0 ? 0.2 : 0.9),
        );
        ctx.lineWidth = (pass === 0 ? 30 : 8) * unit * (0.4 + 0.6 * life);
        ctx.beginPath();
        ctx.moveTo(x1, y1);
        ctx.quadraticCurveTo(cx, cy, x2, y2);
        ctx.stroke();
      }
    };
    const midpoint = (a: TrailPoint, b: TrailPoint): TrailPoint => ({
      x: (a.x + b.x) / 2,
      y: (a.y + b.y) / 2,
      t: (a.t + b.t) / 2,
    });

    // Spline quadratica attraverso i punti medi: curva morbida anche con pochi campioni.
    let cursor = midpoint(trail[0], trail[1]);
    strokePiece(trail[0].x, trail[0].y, trail[0].x, trail[0].y, cursor.x, cursor.y, trail[0].t, 0);
    for (let i = 1; i < trail.length - 1; i++) {
      const next = midpoint(trail[i], trail[i + 1]);
      strokePiece(cursor.x, cursor.y, trail[i].x, trail[i].y, next.x, next.y, trail[i].t, i);
      cursor = next;
    }
    const tail = trail[trail.length - 1];
    strokePiece(cursor.x, cursor.y, tail.x, tail.y, tail.x, tail.y, tail.t, trail.length - 1);
    ctx.restore();
  }

  function updateParticles(dt: number): void {
    for (let i = particles.length - 1; i >= 0; i--) {
      const particle = particles[i];
      particle.life += dt;
      if (particle.life >= particle.ttl) {
        particles.splice(i, 1);
        continue;
      }
      const damping = Math.exp(-particle.drag * dt);
      particle.vx *= damping;
      particle.vy = particle.vy * damping + particle.gravity * dt;
      particle.x += particle.vx * dt;
      particle.y += particle.vy * dt;
      particle.rotation += particle.spin * dt;
    }
  }

  function drawParticles(): void {
    for (const particle of particles) {
      const progress = particle.life / particle.ttl;
      const alpha =
        progress < 0.08 ? progress / 0.08 : 1 - ((progress - 0.08) / 0.92) ** 2;
      const scale = progress > 0.72 ? 1 - ((progress - 0.72) / 0.28) * 0.35 : 1;
      drawShape(
        ctx,
        particle.shape,
        particle.x,
        particle.y,
        particle.size * scale,
        particle.rotation,
        particle.color,
        alpha,
      );
    }
  }

  function drawBubbles(now: number): void {
    if (bubbles.length === 0) return;
    ctx.save();
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';

    for (let i = bubbles.length - 1; i >= 0; i--) {
      const bubble = bubbles[i];
      const age = now - bubble.born;
      if (age >= bubble.ttl) {
        bubbles.splice(i, 1);
        continue;
      }
      const progress = age / bubble.ttl;
      const intro = clamp(age / 0.22, 0, 1);
      const scale = Math.max(0.001, easeOutBack(intro));
      const fade = progress < 0.7 ? 1 : Math.max(0, 1 - (progress - 0.7) / 0.3);
      const x = bubble.x + Math.sin(age * 3.1 + bubble.shape * 1.7) * 5 * unit;
      const y = bubble.y - (1 - (1 - progress) ** 2) * 30 * unit;
      const rotation = bubble.rotation + Math.sin(age * 4 + bubble.shape) * 0.06;
      const radius = bubble.size;

      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(rotation);
      ctx.scale(scale, scale);
      ctx.globalAlpha = fade;

      const contour = Math.max(3, radius * 0.07);
      ctx.fillStyle = 'rgba(8, 6, 28, 0.36)';
      traceBubble(ctx, bubble.shape, 6 * unit, 8 * unit, radius + contour);
      ctx.fill();

      ctx.fillStyle = INK;
      traceBubble(ctx, bubble.shape, 0, 0, radius + contour);
      ctx.fill();

      traceBubble(ctx, bubble.shape, 0, 0, radius);
      ctx.fillStyle = css(bubble.color);
      ctx.fill();
      ctx.lineJoin = 'round';
      ctx.lineWidth = Math.max(3, radius * 0.065);
      ctx.strokeStyle = css(bubble.ring, 0.95);
      ctx.stroke();

      if (bubble.shape === 2) {
        ctx.beginPath();
        ctx.arc(0, 0, radius * 0.8, 0, TAU);
        ctx.setLineDash([radius * 0.16, radius * 0.16]);
        ctx.lineWidth = Math.max(2, radius * 0.04);
        ctx.strokeStyle = css(bubble.ring, 0.55);
        ctx.stroke();
        ctx.setLineDash([]);
      }

      ctx.beginPath();
      ctx.arc(0, 0, radius * 0.68, Math.PI * 1.06, Math.PI * 1.32);
      ctx.lineCap = 'round';
      ctx.lineWidth = Math.max(2.5, radius * 0.055);
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.5)';
      ctx.stroke();

      const fontSize = radius * (bubble.glyph.length > 1 ? 0.58 : 0.92);
      ctx.font = `800 ${fontSize}px "Bricolage Grotesque Variable", "Segoe UI", sans-serif`;
      ctx.fillStyle = INK;
      ctx.fillText(bubble.glyph, 0, radius * 0.04);
      ctx.restore();
    }
    ctx.restore();
  }

  function drawFlash(): void {
    if (flash <= 0.004) return;
    const radius = 300 * unit;
    ctx.save();
    ctx.globalCompositeOperation = 'lighter';
    const glow = ctx.createRadialGradient(flashX, flashY, 0, flashX, flashY, radius);
    glow.addColorStop(0, css(flashColor, flash));
    glow.addColorStop(0.5, css(flashColor, flash * 0.4));
    glow.addColorStop(1, css(flashColor, 0));
    ctx.fillStyle = glow;
    ctx.fillRect(flashX - radius, flashY - radius, radius * 2, radius * 2);
    ctx.restore();
  }

  function frame(timestampMs: number): void {
    if (disposed) return;
    const now = timestampMs / 1000;
    const dt = clamp(now - lastFrame, 0, 0.05);
    lastFrame = now;
    time += dt;

    resize();
    approachPalette(livePalette, targetPalette, 1 - Math.exp(-dt * 2.6));
    energy += (0.35 - energy) * (1 - Math.exp(-dt * 1.2));
    const soundTarget = lastSoundAt >= 0 && now - lastSoundAt < 0.45 ? sound.energy : 0;
    const soundAttack = soundTarget > soundEnergy ? 12 : 2.4;
    soundEnergy += (soundTarget - soundEnergy) * (1 - Math.exp(-dt * soundAttack));
    flash *= Math.exp(-dt * 4.8);
    updateParticles(dt);

    drawBackground();
    drawAmbient();
    drawSoundRipples(now);
    drawPointer();
    drawRipples(now);
    drawTrail(now);
    drawParticles();
    drawBubbles(now);
    drawFlash();

    raf = requestAnimationFrame(frame);
  }

  resize();
  raf = requestAnimationFrame(frame);

  return {
    push,
    pushSound,
    destroy() {
      disposed = true;
      cancelAnimationFrame(raf);
    },
  };
}
