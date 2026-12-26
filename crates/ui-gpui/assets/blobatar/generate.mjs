// Escribe src/widgets/avatar/faces.rs con los personajes de los perfiles (AD-148).
// Uso, desde esta carpeta: npm install --no-save blobatar@2.7.0 && node generate.mjs
import { blobatar } from "blobatar";
import { idleSeeds } from "blobatar/idle";
import { writeFileSync } from "node:fs";

// Elegidos a mano y en este orden para que dos perfiles seguidos no se parezcan.
const PICKED = [
  0, 3, 37, 49, 29, 25, 26, 17, 48, 13, 16, 9, 24, 51, 52, 46, 31, 21, 14, 30, 35, 44, 38, 1,
];

const f = (n) => {
  const s = String(Math.round(n * 100) / 100);
  return s.includes(".") ? s : `${s}.`;
};
const step = (kind, ...n) => `${kind}([${n.map(f).join(", ")}])`;

function path(d) {
  const out = [];
  let x = 0, y = 0;
  for (const [, op, args] of d.matchAll(/([MLHVCQZ])([^MLHVCQZ]*)/g)) {
    const n = (args.match(/-?\d*\.?\d+/g) ?? []).map(Number);
    if (op === "Z") continue;
    if (op === "H") out.push(step("L", (x = n[0]), y));
    else if (op === "V") out.push(step("L", x, (y = n[0])));
    else {
      out.push(step(op, ...n));
      [x, y] = n.slice(-2);
    }
  }
  return out;
}

function circle(cx, cy, r) {
  const k = r * 0.5523;
  return [
    step("M", cx + r, cy),
    step("C", cx + r, cy + k, cx + k, cy + r, cx, cy + r),
    step("C", cx - k, cy + r, cx - r, cy + k, cx - r, cy),
    step("C", cx - r, cy - k, cx - k, cy - r, cx, cy - r),
    step("C", cx + k, cy - r, cx + r, cy - k, cx + r, cy),
  ];
}

const list = (steps) => `&[${steps.join(", ")}]`;

const faces = PICKED.map((i) => {
  const name = `vttvbox-${i}`;
  const [, head, body, eye, eyes] = blobatar(name).match(
    /<g fill="#(\w+)">(.*?)<\/g><g fill="#(\w+)">(.*?)<\/g>/,
  );
  const shapes = (svg) =>
    [...svg.matchAll(/<circle cx="(.*?)" cy="(.*?)" r="(.*?)"\/>|<path d="(.*?)"\/>/g)].map((m) =>
      m[4] ? path(m[4]) : circle(+m[1], +m[2], +m[3]),
    );
  // Un ojo es un superóvalo: su primer y su tercer extremo son opuestos, y dan centro e inclinación.
  const eyesOut = shapes(eyes).map((steps) => {
    const end = (s) => s.match(/-?\d*\.?\d+/g).map(Number).slice(-2);
    const [ax, ay] = end(steps[0]);
    const [bx, by] = end(steps[2]);
    const lean = (Math.atan2(ay - by, ax - bx) * 180) / Math.PI;
    return `Eye { center: [${f((ax + bx) / 2)}, ${f((ay + by) / 2)}], lean: ${f(lean)}, shape: ${list(steps)} }`;
  });
  const s = idleSeeds(name);
  const seeds = ["phase", "bob", "blink", "blinkPhase", "saccade", "saccadePhase", "lookX", "lookY"];
  const snake = (k) => k.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`);
  return `    Face {
        head: 0x${head.toUpperCase()},
        eye: 0x${eye.toUpperCase()},
        body: &[${shapes(body).map(list).join(", ")}],
        eyes: [${eyesOut.join(", ")}],
        idle: Idle { ${seeds.map((k) => `${snake(k)}: ${f(s[k])}`).join(", ")} },
    },`;
});

writeFileSync(
  new URL("../../src/widgets/avatar/faces.rs", import.meta.url),
  `//! Personajes de los perfiles. Generado por \`assets/blobatar/generate.mjs\` con blobatar 2.7.0 (MIT,
//! licencia en \`assets/blobatar/LICENSE.txt\`); no se edita a mano.

use super::{
    Eye, Face, Idle,
    Step::{C, L, M, Q},
};

/// Los personajes, en coordenadas de un lienzo de 100 por 100.
#[rustfmt::skip]
pub(super) const FACES: [Face; ${faces.length}] = [
${faces.join("\n")}
];
`,
);
