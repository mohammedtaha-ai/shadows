import { rgba } from "./palette.ts";

/** Body colours from the lit side to the edge, and the light the floor returns. */
export type BallTones = Readonly<{
  light: string;
  base: string;
  shade: string;
  deep: string;
  bounce: string;
}>;

export const RADIUS = 82;
/** Where a resting ball touches the ground, in character units below the centre. */
export const FLOOR = 88;

/** Tightens under the ball as it lands. `lift` runs from 0 (touching) to 1. */
export function drawContactShadow(
  ctx: CanvasRenderingContext2D,
  lift: number,
): void {
  const spread = 58 - lift * 16;
  ctx.save();
  ctx.translate(0, FLOOR + 3);
  ctx.scale(1, 0.2);
  const shadow = ctx.createRadialGradient(0, 0, spread * 0.2, 0, 0, spread);
  shadow.addColorStop(0, `rgba(18, 6, 20, ${0.55 - lift * 0.27})`);
  shadow.addColorStop(1, "rgba(18, 6, 20, 0)");
  ctx.fillStyle = shadow;
  ctx.beginPath();
  ctx.arc(0, 0, spread, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

/**
 * The shaded sphere, centred on the origin. Features go on top of it;
 * `paintSkin` colours the body itself, under the reflections and inside the edge.
 */
export function drawBall(
  ctx: CanvasRenderingContext2D,
  tones: BallTones,
  lookX: number,
  lookY: number,
  paintSkin?: () => void,
): void {
  // The lit spot slides against the look, which reads as the ball turning.
  const body = ctx.createRadialGradient(
    -RADIUS * 0.32 - lookX * 7,
    -RADIUS * 0.44 - lookY * 6,
    RADIUS * 0.06,
    0,
    0,
    RADIUS * 1.06,
  );
  body.addColorStop(0, tones.light);
  body.addColorStop(0.42, tones.base);
  body.addColorStop(0.82, tones.shade);
  body.addColorStop(1, tones.deep);

  ctx.save();
  ctx.fillStyle = body;
  ctx.beginPath();
  ctx.arc(0, 0, RADIUS, 0, Math.PI * 2);
  ctx.fill();
  ctx.clip();
  paintSkin?.();

  const bounce = ctx.createRadialGradient(
    0,
    RADIUS * 1.2,
    RADIUS * 0.2,
    0,
    RADIUS * 1.2,
    RADIUS * 0.86,
  );
  bounce.addColorStop(0, rgba(tones.bounce, 0.85));
  bounce.addColorStop(1, rgba(tones.bounce, 0));
  ctx.fillStyle = bounce;
  ctx.fillRect(-RADIUS, 0, RADIUS * 2, RADIUS);

  const sheen = ctx.createLinearGradient(0, -RADIUS * 0.94, 0, -RADIUS * 0.2);
  sheen.addColorStop(0, "rgba(255, 255, 255, 0.62)");
  sheen.addColorStop(1, "rgba(255, 255, 255, 0)");
  ctx.fillStyle = sheen;
  ctx.beginPath();
  ctx.ellipse(
    -lookX * 5,
    -RADIUS * 0.56,
    RADIUS * 0.68,
    RADIUS * 0.37,
    0,
    0,
    Math.PI * 2,
  );
  ctx.fill();
  ctx.restore();

  // A dark edge keeps the outline clean on a light or a dark desktop.
  ctx.strokeStyle = rgba(tones.deep, 0.8);
  ctx.lineWidth = 2.4;
  ctx.beginPath();
  ctx.arc(0, 0, RADIUS - 1, 0, Math.PI * 2);
  ctx.stroke();
}

/** The hard reflections, drawn last so the face sits under the glass. */
export function drawGloss(ctx: CanvasRenderingContext2D): void {
  ctx.save();
  ctx.lineCap = "round";
  ctx.strokeStyle = "rgba(255, 255, 255, 0.88)";
  ctx.lineWidth = 8;
  ctx.beginPath();
  ctx.arc(0, 0, RADIUS * 0.82, Math.PI * 1.13, Math.PI * 1.31);
  ctx.stroke();
  ctx.beginPath();
  ctx.arc(0, 0, RADIUS * 0.82, Math.PI * 1.385, Math.PI * 1.395);
  ctx.stroke();
  ctx.strokeStyle = "rgba(255, 255, 255, 0.3)";
  ctx.lineWidth = 3.4;
  ctx.beginPath();
  ctx.arc(0, 0, RADIUS * 0.91, Math.PI * 0.1, Math.PI * 0.31);
  ctx.stroke();
  ctx.restore();
}
