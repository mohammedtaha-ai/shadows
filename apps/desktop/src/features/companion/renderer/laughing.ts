import type { CharacterFrame } from "../types.ts";
import {
  drawBall,
  drawContactShadow,
  drawGloss,
  FLOOR,
  RADIUS,
  type BallTones,
} from "./ball.ts";
import { rgba } from "./palette.ts";

const tones: BallTones = {
  light: "#fff7bd",
  base: "#ffd338",
  shade: "#f8991c",
  deep: "#a04707",
  bounce: "#ffe88a",
};
const ink = "#5a2406";
const blush = "#ff5f45";

// Half a turn is one hop, so the sway changes side with every bounce.
const HOP_SPEED = 5.4;
// Time zero is the only frame under reduced motion: it has to be a laugh caught
// in the air with tears already flying, not the squash of a landing.
const HOP_START = 0.95;
const EYE = { x: 31, y: -15 };

export function drawLaughing(
  ctx: CanvasRenderingContext2D,
  frame: CharacterFrame,
): void {
  const { time, lookX, lookY } = frame;
  const beat = time * HOP_SPEED + HOP_START;
  const hop = Math.abs(Math.sin(beat));
  const landing = (1 - hop) ** 3;

  ctx.save();
  ctx.translate(frame.cx, frame.cy);
  ctx.scale(frame.scale, frame.scale);
  drawContactShadow(ctx, hop);

  ctx.save();
  // Squash and sway pivot on the ground, so a landing never sinks into it.
  ctx.translate(Math.sin(time * 27) * 0.8, FLOOR - hop * 20);
  ctx.rotate(
    Math.sin(beat) * 0.1 + frame.tilt * 0.5 + frame.earringAngle * 0.16,
  );
  ctx.scale(1 + landing * 0.09, 1 - landing * 0.1 + hop * 0.02);
  ctx.translate(0, -RADIUS);
  drawBall(ctx, tones, lookX, lookY);

  ctx.save();
  ctx.translate(lookX * 9, lookY * 6);
  for (const side of [-1, 1]) {
    drawCheek(ctx, side);
    drawSquint(ctx, side, beat);
  }
  drawMouth(ctx, hop, beat);
  for (const side of [-1, 1]) {
    // The tear that is still held in the corner of the eye.
    drawTear(
      ctx,
      side * (EYE.x + 25),
      EYE.y + 14,
      11.5 + Math.sin(beat * 2 + side) * 1.3,
      side * -0.62,
    );
  }
  ctx.restore();
  drawGloss(ctx);
  ctx.restore();

  // Thrown tears have left the ball: they keep their own arc through the bounce.
  for (const side of [-1, 1]) drawThrownTears(ctx, side, time, lookX, lookY);
  ctx.restore();
}

function drawCheek(ctx: CanvasRenderingContext2D, side: number): void {
  const x = side * 51,
    y = 14;
  const glow = ctx.createRadialGradient(x, y, 2, x, y, 19);
  glow.addColorStop(0, rgba(blush, 0.62));
  glow.addColorStop(1, rgba(blush, 0));
  ctx.fillStyle = glow;
  ctx.beginPath();
  ctx.arc(x, y, 19, 0, Math.PI * 2);
  ctx.fill();
}

function drawSquint(
  ctx: CanvasRenderingContext2D,
  side: number,
  beat: number,
): void {
  const squeeze = 0.86 + Math.sin(beat * 2) * 0.14;
  ctx.save();
  ctx.translate(side * EYE.x, EYE.y);
  ctx.scale(side, 1);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.strokeStyle = ink;

  ctx.lineWidth = 8.5;
  ctx.beginPath();
  ctx.moveTo(-16, 6);
  ctx.quadraticCurveTo(-1, -22 * squeeze, 16, 7);
  ctx.stroke();

  // The skin pinched at the outer corner is what sells a real squint.
  ctx.lineWidth = 3.2;
  ctx.beginPath();
  ctx.moveTo(22, -4);
  ctx.lineTo(28, -9 - squeeze * 2);
  ctx.stroke();

  ctx.strokeStyle = "rgba(255, 214, 150, 0.55)";
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(-10, -2.5 * squeeze);
  ctx.quadraticCurveTo(-2, -12.5 * squeeze, 6, -4 * squeeze);
  ctx.stroke();

  ctx.strokeStyle = ink;
  ctx.lineWidth = 5.4;
  ctx.beginPath();
  ctx.moveTo(-11, -23 - squeeze * 3);
  ctx.quadraticCurveTo(2, -34 - squeeze * 3, 15, -23 - squeeze);
  ctx.stroke();
  ctx.restore();
}

function drawMouth(
  ctx: CanvasRenderingContext2D,
  hop: number,
  beat: number,
): void {
  const width = 41,
    drop = 40 + hop * 7 + Math.sin(beat * 4) * 1.6;
  ctx.save();
  ctx.translate(0, 9);
  const outline = () => {
    ctx.beginPath();
    ctx.moveTo(-width, 0);
    ctx.quadraticCurveTo(0, 13, width, 0);
    ctx.bezierCurveTo(width + 2, drop * 0.62, width * 0.56, drop, 0, drop);
    ctx.bezierCurveTo(-width * 0.56, drop, -width - 2, drop * 0.62, -width, 0);
    ctx.closePath();
  };

  const inside = ctx.createLinearGradient(0, 0, 0, drop);
  inside.addColorStop(0, "#3d0612");
  inside.addColorStop(1, "#97202f");
  outline();
  ctx.fillStyle = inside;
  ctx.fill();

  ctx.save();
  outline();
  ctx.clip();
  const tongueY = drop + 3 - hop * 3;
  const tongue = ctx.createRadialGradient(-6, tongueY - 13, 2, 0, tongueY, 28);
  tongue.addColorStop(0, "#ffa9a6");
  tongue.addColorStop(1, "#e4475c");
  ctx.fillStyle = tongue;
  ctx.beginPath();
  ctx.ellipse(0, tongueY, 25, 17, 0, 0, Math.PI * 2);
  ctx.fill();

  const teeth = ctx.createLinearGradient(0, 0, 0, 19);
  teeth.addColorStop(0, "#dfe5f3");
  teeth.addColorStop(0.5, "#ffffff");
  ctx.fillStyle = teeth;
  ctx.beginPath();
  ctx.moveTo(-width - 4, -4);
  ctx.lineTo(width + 4, -4);
  ctx.lineTo(width - 3, 11);
  ctx.quadraticCurveTo(0, 25, -width + 3, 11);
  ctx.closePath();
  ctx.fill();
  ctx.restore();

  outline();
  ctx.strokeStyle = ink;
  ctx.lineWidth = 4.6;
  ctx.lineJoin = "round";
  ctx.stroke();

  ctx.lineCap = "round";
  ctx.lineWidth = 4;
  for (const side of [-1, 1]) {
    ctx.beginPath();
    ctx.moveTo(side * (width - 3), -5);
    ctx.quadraticCurveTo(side * (width + 4), -4, side * (width + 5), 3);
    ctx.stroke();
  }
  ctx.restore();
}

/** One glossy drop. At angle 0 its tip points up. */
function drawTear(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  size: number,
  angle: number,
): void {
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  ctx.scale(size, size);
  const water = ctx.createLinearGradient(-0.6, -1.2, 0.5, 1);
  water.addColorStop(0, "#f0fbff");
  water.addColorStop(0.45, "#7ed2ff");
  water.addColorStop(1, "#2483ee");
  ctx.fillStyle = water;
  ctx.beginPath();
  ctx.moveTo(0, -1.6);
  ctx.bezierCurveTo(0.22, -0.95, 0.96, -0.5, 0.96, 0.12);
  ctx.bezierCurveTo(0.96, 0.7, 0.53, 1.04, 0, 1.04);
  ctx.bezierCurveTo(-0.53, 1.04, -0.96, 0.7, -0.96, 0.12);
  ctx.bezierCurveTo(-0.96, -0.5, -0.22, -0.95, 0, -1.6);
  ctx.closePath();
  ctx.fill();
  ctx.strokeStyle = "rgba(16, 84, 170, 0.6)";
  ctx.lineWidth = 1.5 / size;
  ctx.stroke();
  ctx.fillStyle = "rgba(255, 255, 255, 0.92)";
  ctx.beginPath();
  ctx.ellipse(-0.4, 0.06, 0.17, 0.34, 0.3, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

function drawThrownTears(
  ctx: CanvasRenderingContext2D,
  side: number,
  time: number,
  lookX: number,
  lookY: number,
): void {
  const sizes = [8.6, 6, 7.2];
  for (let i = 0; i < sizes.length; i++) {
    const turn = time * 0.95 + i / sizes.length + (side > 0 ? 0.42 : 0.25);
    const age = turn - Math.floor(turn);
    const reach = 52 + i * 5,
      rise = 76 - i * 9,
      fall = 134;
    ctx.save();
    ctx.globalAlpha *= 1 - Math.max(0, (age - 0.72) / 0.28);
    drawTear(
      ctx,
      side * (76 + reach * age) + lookX * 7,
      -16 - rise * age + fall * age * age + lookY * 6,
      // It swells beside the held tear instead of appearing at full size.
      Math.max(0.1, sizes[i] * Math.min(1, age * 4)),
      Math.atan2(-side * reach, fall * 2 * age - rise),
    );
    ctx.restore();
  }
}
