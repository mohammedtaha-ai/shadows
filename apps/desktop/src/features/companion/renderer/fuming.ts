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
  light: "#ffb48c",
  base: "#f4402e",
  shade: "#b81522",
  deep: "#560410",
  bounce: "#ff7f4d",
};
const ink = "#430610";

// Anger builds slowly and is let out fast; everything on the face follows it.
const CYCLE = 2.8;
const RISE = 0.78;
// Time zero is the only frame under reduced motion, so it starts near the top.
const CYCLE_START = 0.62;
const PUFFS = 5;
const PUFF_LIFE = 1.9;

function pressureAt(time: number): number {
  const turn = time / CYCLE + CYCLE_START;
  const at = turn - Math.floor(turn);
  const level = at < RISE ? at / RISE : (1 - at) / (1 - RISE);
  return level * level * (3 - 2 * level);
}

export function drawFuming(
  ctx: CanvasRenderingContext2D,
  frame: CharacterFrame,
): void {
  const { time, lookX, lookY } = frame;
  const pressure = pressureAt(time);
  const tremble = 0.22 + pressure * 0.78;
  const swell = 1 + pressure * 0.055;

  ctx.save();
  ctx.translate(frame.cx, frame.cy);
  ctx.scale(frame.scale, frame.scale);
  // Behind the ball, so the puffs come out from its sides.
  for (const side of [-1, 1]) drawSteam(ctx, side, time);
  drawContactShadow(ctx, 0);

  ctx.save();
  ctx.translate(
    (Math.sin(time * 47) + Math.sin(time * 71 + 1) * 0.5) * 2.3 * tremble,
    FLOOR + Math.sin(time * 59) * tremble,
  );
  ctx.rotate(
    Math.sin(time * 43) * 0.022 * tremble +
      frame.tilt * 0.4 +
      frame.earringAngle * 0.08,
  );
  ctx.scale(swell, swell);
  ctx.translate(0, -RADIUS);
  drawBall(ctx, tones, lookX, lookY, () => paintHeat(ctx, pressure));

  ctx.save();
  ctx.translate(lookX * 9, lookY * 6);
  drawMouth(ctx, time, pressure, tremble);
  for (const side of [-1, 1]) {
    ctx.save();
    ctx.scale(side, 1);
    drawGlare(ctx, side, frame, pressure);
    drawBrow(ctx, time, pressure, tremble);
    ctx.restore();
  }
  drawVein(ctx, time, pressure);
  ctx.restore();
  drawGloss(ctx);
  ctx.restore();
  ctx.restore();
}

/** Dark red that climbs the ball like a thermometer. */
function paintHeat(ctx: CanvasRenderingContext2D, pressure: number): void {
  const level = RADIUS - pressure * RADIUS * 2;
  const heat = ctx.createLinearGradient(0, level - 26, 0, level + 26);
  heat.addColorStop(0, "rgba(196, 0, 30, 0)");
  heat.addColorStop(1, "rgba(196, 0, 30, 0.5)");
  ctx.fillStyle = heat;
  ctx.fillRect(-RADIUS, -RADIUS, RADIUS * 2, RADIUS * 2);
}

/** One eye, in coordinates where the outer side of the face is to the right. */
function drawGlare(
  ctx: CanvasRenderingContext2D,
  side: number,
  frame: CharacterFrame,
  pressure: number,
): void {
  const drop = pressure * 5;
  ctx.save();
  // The brow cuts the eye: nothing of it shows above this line.
  ctx.beginPath();
  ctx.moveTo(-4, 8 + drop);
  ctx.lineTo(62, -35 + drop);
  ctx.lineTo(62, 60);
  ctx.lineTo(-4, 60);
  ctx.closePath();
  ctx.clip();
  ctx.translate(30, 0);
  ctx.scale(1, Math.max(0.08, 1 - frame.blinkProgress));

  const white = ctx.createRadialGradient(-2, -3, 2, 0, 0, 17);
  white.addColorStop(0, "#ffffff");
  white.addColorStop(0.7, "#fff1e6");
  white.addColorStop(1, "#ffb39a");
  ctx.fillStyle = white;
  ctx.beginPath();
  ctx.ellipse(0, 0, 17, 16, 0, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = ink;
  ctx.lineWidth = 3;
  ctx.stroke();

  // Look is in screen space, while this eye may be mirrored.
  const x = -4 + frame.lookX * 4 * side,
    y = 3 + frame.lookY * 3;
  const pupil = ctx.createRadialGradient(x, y + 2, 1, x, y, 7.6);
  pupil.addColorStop(0, "#8f1a1a");
  pupil.addColorStop(0.55, "#2a0408");
  pupil.addColorStop(1, "#160204");
  ctx.fillStyle = pupil;
  ctx.beginPath();
  ctx.arc(x, y, 7.6 - pressure * 1.6, 0, Math.PI * 2);
  ctx.fill();
  ctx.fillStyle = "rgba(255, 255, 255, 0.95)";
  ctx.beginPath();
  // Both glints sit on the same side of the face, where the light is.
  ctx.arc(x - 2.4 * side, y - 2.4, 2, 0, Math.PI * 2);
  ctx.fill();
  ctx.restore();
}

function drawBrow(
  ctx: CanvasRenderingContext2D,
  time: number,
  pressure: number,
  tremble: number,
): void {
  ctx.save();
  ctx.translate(0, pressure * 5 + Math.sin(time * 31) * 0.7 * tremble);
  const hair = ctx.createLinearGradient(0, -38, 0, 4);
  hair.addColorStop(0, "#7c1420");
  hair.addColorStop(1, ink);
  ctx.fillStyle = hair;
  ctx.strokeStyle = hair;
  ctx.lineWidth = 5;
  ctx.lineJoin = "round";
  ctx.beginPath();
  ctx.moveTo(7, -10);
  ctx.quadraticCurveTo(30, -21, 53, -39);
  ctx.quadraticCurveTo(56, -34, 53, -31);
  ctx.quadraticCurveTo(32, -12, 9, 1);
  ctx.closePath();
  ctx.fill();
  ctx.stroke();
  ctx.strokeStyle = "rgba(255, 158, 128, 0.42)";
  ctx.lineWidth = 2;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.moveTo(14, -12);
  ctx.quadraticCurveTo(32, -21, 48, -34);
  ctx.stroke();
  ctx.restore();
}

function drawMouth(
  ctx: CanvasRenderingContext2D,
  time: number,
  pressure: number,
  tremble: number,
): void {
  const width = 33 + pressure * 4;
  // Heights of the two lips at `at`, from 0 (left corner) to 1 (right corner).
  const upper = (at: number) => 17 - 64 * at * (1 - at);
  const lower = (at: number) => 27 - 36 * at * (1 - at);
  ctx.save();
  ctx.translate(Math.sin(time * 53) * tremble, 33);
  const outline = () => {
    ctx.beginPath();
    ctx.moveTo(-width, 17);
    ctx.quadraticCurveTo(0, -15, width, 17);
    ctx.quadraticCurveTo(width + 3, 26, width - 4, 27);
    ctx.quadraticCurveTo(0, 9, -width + 4, 27);
    ctx.quadraticCurveTo(-width - 3, 26, -width, 17);
    ctx.closePath();
  };
  const teeth = ctx.createLinearGradient(0, 0, 0, 28);
  teeth.addColorStop(0, "#ffffff");
  teeth.addColorStop(1, "#dcdfec");
  outline();
  ctx.fillStyle = teeth;
  ctx.fill();

  ctx.save();
  outline();
  ctx.clip();
  ctx.strokeStyle = rgba(ink, 0.72);
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(-width - 2, 22);
  ctx.quadraticCurveTo(0, -3, width + 2, 22);
  for (const at of [0.14, 0.32, 0.5, 0.68, 0.86]) {
    const x = (at * 2 - 1) * width;
    ctx.moveTo(x, upper(at) - 2);
    ctx.lineTo(x, lower(at) + 2);
  }
  ctx.stroke();
  ctx.restore();

  outline();
  ctx.strokeStyle = ink;
  ctx.lineWidth = 4.8;
  ctx.lineJoin = "round";
  ctx.stroke();
  ctx.restore();
}

/** A swollen vein on the forehead that throbs harder as the pressure climbs. */
function drawVein(
  ctx: CanvasRenderingContext2D,
  time: number,
  pressure: number,
): void {
  const size = 0.82 + pressure * 0.2 + Math.sin(time * 10) * 0.09;
  ctx.save();
  ctx.translate(27, -53);
  ctx.rotate(0.22);
  ctx.scale(size, size);
  ctx.lineCap = "round";
  // Four bent ridges pushing away from one point.
  const ridges = () => {
    ctx.beginPath();
    for (const [x, y] of [
      [1, 1],
      [-1, 1],
      [-1, -1],
      [1, -1],
    ]) {
      ctx.moveTo(x * 3.4, y * 12);
      ctx.quadraticCurveTo(x * 3.4, y * 3.4, x * 12, y * 3.4);
    }
    ctx.stroke();
  };
  ctx.strokeStyle = "#7a0a18";
  ctx.lineWidth = 5;
  ridges();
  ctx.translate(-0.5, -0.9);
  ctx.strokeStyle = "rgba(255, 146, 120, 0.7)";
  ctx.lineWidth = 1.5;
  ridges();
  ctx.restore();
}

function drawSteam(
  ctx: CanvasRenderingContext2D,
  side: number,
  time: number,
): void {
  for (let i = 0; i < PUFFS; i++) {
    const turn = time / PUFF_LIFE + i / PUFFS + (side > 0 ? 0.07 : 0);
    const age = turn - Math.floor(turn);
    // A puff keeps the force it left with, so each outburst travels outwards.
    const force = pressureAt(time - age * PUFF_LIFE);
    const spread = 1 - (1 - age) ** 2;
    const radius = (5 + 13 * spread) * (0.45 + 0.55 * force);
    ctx.save();
    ctx.globalAlpha *= Math.min(1, age * 8) * (1 - age) ** 0.9;
    ctx.translate(
      side * (66 + 55 * spread * (0.6 + 0.4 * force)),
      -20 - 12 * age - 62 * age * age,
    );
    ctx.rotate(side * (i * 1.3 + age * 0.9));
    drawPuff(ctx, radius);
    ctx.restore();
  }
}

function drawPuff(ctx: CanvasRenderingContext2D, radius: number): void {
  const lobes = [
    [0, 0, 1],
    [-0.78, 0.22, 0.68],
    [0.74, 0.26, 0.64],
    [0.12, -0.62, 0.7],
  ];
  // One path for all lobes: separate fills would show their overlaps.
  const cloud = (grow: number) => {
    ctx.beginPath();
    for (const [x, y, size] of lobes) {
      ctx.moveTo(x * radius + size * radius + grow, y * radius);
      ctx.arc(x * radius, y * radius, size * radius + grow, 0, Math.PI * 2);
    }
    ctx.fill();
  };
  // White steam disappears on a white desktop without this darker edge.
  ctx.fillStyle = "rgba(98, 108, 142, 0.5)";
  cloud(1.2);
  const steam = ctx.createRadialGradient(
    -radius * 0.3,
    -radius * 0.5,
    0,
    0,
    0,
    radius * 1.6,
  );
  steam.addColorStop(0, "#ffffff");
  steam.addColorStop(0.55, "#eef2fb");
  steam.addColorStop(1, "#b4bfda");
  ctx.fillStyle = steam;
  cloud(0);
}
