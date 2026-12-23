/** Round things that fall, roll and lie on each other. Lengths are in CSS pixels, times in seconds. */
export type Body = { x: number; y: number; angle: number; vx: number; vy: number; spin: number; r: number; art: number; fromX: number; fromY: number; fromAngle: number };

const GRAVITY = 2400, STEPS = 4, ROUNDS = 3, GRIP = 0.9, FASTEST = 2600;

export class Pile {
  bodies: Body[] = [];
  held: Body | null = null;
  hand = { x: 0, y: 0 };
  width = 0;
  height = 0;

  drop(x: number, y: number, r: number, art: number) {
    const angle = (Math.random() - 0.5) * 1.6;
    this.bodies.push({ x, y, r, art, angle, vx: (Math.random() - 0.5) * 90, vy: 300, spin: (Math.random() - 0.5) * 5, fromX: x, fromY: y, fromAngle: angle });
  }

  at(x: number, y: number) {
    return this.bodies.filter((body) => Math.hypot(body.x - x, body.y - y) < body.r * 1.25).pop() ?? null;
  }

  /** Throws everything near a point up and away from it. */
  burst(x: number, y: number, reach: number) {
    for (const body of this.bodies) {
      const dx = body.x - x, dy = body.y - y, far = Math.hypot(dx, dy) || 1;
      if (far > reach) continue;
      const push = 1300 * (1 - far / reach);
      body.vx += (dx / far) * push;
      body.vy += (dy / far) * push * 0.5 - push;
      body.spin += (dx / far) * 9;
    }
  }

  /** Moves everything on. Returns how fast the fastest one still is. */
  step(seconds: number) {
    const h = seconds / STEPS;
    let fastest = 0;
    for (let step = 0; step < STEPS; step++) {
      for (const body of this.bodies) {
        body.fromX = body.x;
        body.fromY = body.y;
        body.fromAngle = body.angle;
        if (body === this.held) {
          body.x += (this.hand.x - body.x) * 0.2;
          body.y += (this.hand.y - body.y) * 0.2;
          continue;
        }
        body.vy += GRAVITY * h;
        body.x += body.vx * h;
        body.y += body.vy * h;
        body.angle += body.spin * h;
      }
      for (let round = 0; round < ROUNDS; round++) this.separate();
      for (const body of this.bodies) {
        body.vx = (body.x - body.fromX) / h;
        body.vy = (body.y - body.fromY) / h;
        body.spin = ((body.angle - body.fromAngle) / h) * 0.995;
        const speed = Math.hypot(body.vx, body.vy), slower = Math.min(1, FASTEST / (speed || 1)) * 0.998;
        body.vx *= slower;
        body.vy *= slower;
        fastest = Math.max(fastest, speed);
      }
    }
    return fastest;
  }

  private separate() {
    const { bodies, held, width, height } = this;
    for (let i = 0; i < bodies.length; i++) {
      const a = bodies[i];
      for (let j = i + 1; j < bodies.length; j++) {
        const b = bodies[j], reach = a.r + b.r, dx = b.x - a.x, dy = b.y - a.y;
        if (dx > reach || dx < -reach || dy > reach || dy < -reach) continue;
        const far = Math.hypot(dx, dy) || 0.01;
        if (far < reach) touch(a, b, dx / far, dy / far, reach - far, a === held ? 0 : 1, b === held ? 0 : 1);
      }
      const free = a === held ? 0 : 1;
      if (a.y + a.r > height) touch(a, null, 0, 1, a.y + a.r - height, free, 0);
      if (a.x < a.r) touch(a, null, -1, 0, a.r - a.x, free, 0);
      if (a.x + a.r > width) touch(a, null, 1, 0, a.x + a.r - width, free, 0);
    }
  }
}

/** Pushes two that overlap apart, and lets them grip each other so they roll. Without a second one it is the floor or a side. */
function touch(a: Body, b: Body | null, nx: number, ny: number, depth: number, freeA: number, freeB: number) {
  const free = freeA + freeB;
  if (!free) return;
  const push = depth / free, tx = -ny, ty = nx;
  a.x -= nx * push * freeA;
  a.y -= ny * push * freeA;
  let slide = (a.x - a.fromX) * tx + (a.y - a.fromY) * ty + (a.angle - a.fromAngle) * a.r;
  if (b) {
    b.x += nx * push * freeB;
    b.y += ny * push * freeB;
    slide -= (b.x - b.fromX) * tx + (b.y - b.fromY) * ty - (b.angle - b.fromAngle) * b.r;
  }
  const most = GRIP * depth, hold = Math.max(-most, Math.min(most, slide / (3 * free)));
  a.x -= tx * hold * freeA;
  a.y -= ty * hold * freeA;
  a.angle -= (2 * hold * freeA) / a.r;
  if (b) {
    b.x += tx * hold * freeB;
    b.y += ty * hold * freeB;
    b.angle -= (2 * hold * freeB) / b.r;
  }
}
