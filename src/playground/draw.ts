import { css, type Rgb } from './palettes';

export type Shape = 'dash' | 'dot' | 'star' | 'triangle' | 'ring' | 'flower' | 'squiggle';

const TAU = Math.PI * 2;

function traceStar(ctx: CanvasRenderingContext2D, outer: number, inner: number): void {
  ctx.beginPath();
  for (let i = 0; i < 10; i++) {
    const radius = i % 2 === 0 ? outer : inner;
    const angle = -Math.PI / 2 + (i * Math.PI) / 5;
    const x = Math.cos(angle) * radius;
    const y = Math.sin(angle) * radius;
    if (i === 0) ctx.moveTo(x, y);
    else ctx.lineTo(x, y);
  }
  ctx.closePath();
}

/** Disegna una forma colorata centrata in (x, y). Non modifica lo stato globale del canvas. */
export function drawShape(
  ctx: CanvasRenderingContext2D,
  shape: Shape,
  x: number,
  y: number,
  size: number,
  rotation: number,
  color: Rgb,
  alpha: number,
): void {
  if (alpha <= 0.005 || size <= 0.2) return;

  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(rotation);
  ctx.globalAlpha = Math.min(1, alpha);
  ctx.fillStyle = css(color);
  ctx.strokeStyle = css(color);
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  switch (shape) {
    case 'dash': {
      const length = size * 2.4;
      const thickness = Math.max(2.5, size * 0.62);
      ctx.beginPath();
      ctx.roundRect(-length / 2, -thickness / 2, length, thickness, thickness / 2);
      ctx.fill();
      break;
    }
    case 'dot': {
      ctx.beginPath();
      ctx.arc(0, 0, size * 0.64, 0, TAU);
      ctx.fill();
      break;
    }
    case 'star': {
      traceStar(ctx, size * 1.1, size * 0.5);
      ctx.fill();
      ctx.lineWidth = Math.max(1.5, size * 0.16);
      ctx.stroke();
      break;
    }
    case 'triangle': {
      ctx.lineWidth = Math.max(2, size * 0.42);
      ctx.beginPath();
      ctx.moveTo(0, -size);
      ctx.lineTo(size * 0.92, size * 0.72);
      ctx.lineTo(-size * 0.92, size * 0.72);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();
      break;
    }
    case 'ring': {
      ctx.lineWidth = Math.max(2, size * 0.34);
      ctx.beginPath();
      ctx.arc(0, 0, size * 0.8, 0, TAU);
      ctx.stroke();
      break;
    }
    case 'flower': {
      for (let i = 0; i < 5; i++) {
        const angle = (i * TAU) / 5;
        ctx.beginPath();
        ctx.ellipse(
          Math.cos(angle) * size * 0.62,
          Math.sin(angle) * size * 0.62,
          size * 0.52,
          size * 0.34,
          angle,
          0,
          TAU,
        );
        ctx.fill();
      }
      ctx.fillStyle = 'rgba(255, 252, 240, 0.9)';
      ctx.beginPath();
      ctx.arc(0, 0, size * 0.32, 0, TAU);
      ctx.fill();
      break;
    }
    case 'squiggle': {
      ctx.lineWidth = Math.max(2.5, size * 0.42);
      ctx.beginPath();
      ctx.moveTo(-size * 1.3, 0);
      ctx.bezierCurveTo(-size * 0.65, -size * 0.95, -size * 0.2, size * 0.95, size * 0.35, 0);
      ctx.bezierCurveTo(size * 0.65, -size * 0.55, size * 0.95, -size * 0.35, size * 1.3, 0);
      ctx.stroke();
      break;
    }
  }

  ctx.restore();
}
