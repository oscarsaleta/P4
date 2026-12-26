import type {
  ColorPalette,
  DirectionArrowDto,
  LimitCycleDto,
  OrbitDto,
  PolylineDto,
  SaddleConnectionDto,
  SingularityDto,
  StudyResult,
  ViewSettings,
} from './types';

export interface Camera {
  cx: number;
  cy: number;
  scale: number;
}

export interface SceneData {
  study: StudyResult | null;
  orbits: OrbitDto[];
  separatrices: OrbitDto[];
  arbitraryCurves: PolylineDto[];
  isoclines: PolylineDto[];
  limitCycles: LimitCycleDto[];
  view: ViewSettings;
  palette: ColorPalette;
  lcDraftPoint?: [number, number] | null;
  directionField?: DirectionArrowDto[];
  showFlowArrows?: boolean;
  connections?: SaddleConnectionDto[];
  highlightedSingularityIndex?: number | null;
  selectedSeparatrixIndex?: number | null;
}

/**
 * Find the index of the singularity nearest to screen coordinates `(px, py)`
 * within `hitRadiusPx`, or `null` if none is close enough.
 */
export function findHoveredSingularity(
  px: number,
  py: number,
  width: number,
  height: number,
  cam: Camera,
  singularities: SingularityDto[],
  hitRadiusPx = 14,
): number | null {
  let bestIdx: number | null = null;
  let bestDist = hitRadiusPx;
  for (const s of singularities) {
    if (!s.view_pos) continue;
    const [u, v] = s.view_pos;
    if (!Number.isFinite(u) || !Number.isFinite(v)) continue;
    const [sx, sy] = worldToScreen(u, v, width, height, cam);
    const d = Math.hypot(px - sx, py - sy);
    if (d <= bestDist) {
      bestDist = d;
      bestIdx = s.index;
    }
  }
  return bestIdx;
}

export function defaultCamera(width: number, height: number, view: ViewSettings): Camera {
  const pad = 0.86;
  if (view.kind === 'disc') {
    return { cx: 0, cy: 0, scale: (Math.min(width, height) * pad) / 2 };
  }
  const dx = Math.max(1e-6, view.x_max - view.x_min);
  const dy = Math.max(1e-6, view.y_max - view.y_min);
  return {
    cx: (view.x_min + view.x_max) / 2,
    cy: (view.y_min + view.y_max) / 2,
    scale: Math.min(width / dx, height / dy) * pad,
  };
}

export function worldToScreen(
  u: number,
  v: number,
  width: number,
  height: number,
  cam: Camera,
): [number, number] {
  return [width / 2 + (u - cam.cx) * cam.scale, height / 2 - (v - cam.cy) * cam.scale];
}

export function screenToWorld(
  px: number,
  py: number,
  width: number,
  height: number,
  cam: Camera,
): [number, number] {
  return [cam.cx + (px - width / 2) / cam.scale, cam.cy - (py - height / 2) / cam.scale];
}

/**
 * Inverse map from view coordinate `(u, v)` to Cartesian `(x, y)`
 * matching `crates/p4-ode/src/charts.rs` for interactive clicking across
 * Poincaré discs, Poincaré–Lyapunov `(p, q)` annuli, Planar views, and `U1/V1/U2/V2` charts.
 */
export function viewToR2(
  u: number,
  v: number,
  view: ViewSettings,
  p = 1,
  q = 1,
): [number, number] | null {
  if (!Number.isFinite(u) || !Number.isFinite(v)) return null;
  if (view.kind === 'plane') return [u, v];
  const isPl = p !== 1 || q !== 1;
  if (view.kind === 'disc') {
    if (isPl) {
      const rView = Math.hypot(u, v);
      if (rView >= 1 - 1e-6) return null;
      const inner = 0.25;
      if (rView <= inner) {
        return [u / inner, v / inner];
      }
      const r = (1 - rView) / (1 - inner);
      if (r <= 1e-12) return null;
      const theta = Math.atan2(v, u);
      return [Math.cos(theta) / r ** p, Math.sin(theta) / r ** q];
    }
    if (!Number.isFinite(view.projection) || view.projection > 0) return null;
    const r2 = u * u + v * v;
    if (r2 >= 1 - 1e-6) return null;
    if (view.projection === 0) {
      const z = Math.sqrt(Math.max(1e-12, 1 - r2));
      return [u / z, v / z];
    }
    const proj = view.projection;
    const p2 = proj * proj;
    const disc = Math.sqrt(Math.max(0, p2 * (1 - r2) + r2));
    const k = (disc - r2) / (p2 + r2);
    const z = -k * proj;
    if (Math.abs(z) < 1e-12) return null;
    return [((1 + k) * u) / z, ((1 + k) * v) / z];
  }
  // Directional infinity charts: u1, v1, u2, v2 (v = z2, u = z1)
  if (Math.abs(v) < 1e-9 || (isPl && v <= 0)) return null;
  const vp = v ** p;
  const vq = v ** q;
  if (Math.abs(vp) < 1e-30 || Math.abs(vq) < 1e-30) return null;
  switch (view.kind) {
    case 'u1':
      return [1 / vp, u / vq];
    case 'v1':
      return [-1 / vp, u / vq];
    case 'u2':
      return [u / vp, 1 / vq];
    case 'v2':
      return [u / vp, -1 / vq];
  }
}

export function singularityShape(
  kind: SingularityDto['kind'],
): 'square' | 'diamond' | 'triangle' | 'cross' | 'ring_dot' | 'hollow_diamond' {
  switch (kind) {
    case 'saddle':
    case 'node':
      return 'square';
    case 'strong_focus':
    case 'weak_focus':
    case 'center':
      return 'diamond';
    case 'semi_elementary':
      return 'triangle';
    case 'pseudo_equilibrium':
      return 'ring_dot';
    case 'fold_point':
      return 'hollow_diamond';
    default:
      return 'cross';
  }
}

export function singularityColor(s: SingularityDto, p: ColorPalette): string {
  switch (s.kind) {
    case 'saddle':
      return p.saddle;
    case 'node':
      return s.stability === 'unstable' ? p.node_unstable : p.node_stable;
    case 'strong_focus':
      return s.stability === 'unstable' ? p.focus_unstable : p.focus_stable;
    case 'weak_focus':
      if (s.stability === 'unstable') return p.focus_unstable;
      if (s.stability === 'stable') return p.focus_stable;
      return p.weak_focus_unknown ?? p.foreground;
    case 'center':
      return p.center;
    case 'semi_elementary':
      if (s.stype1 === 5) return p.node_unstable;
      if (s.stype1 === 6 || s.stype1 === 7) return p.saddle;
      if (s.stype1 === 8) return p.node_stable;
      return p.semi_elementary;
    case 'pseudo_equilibrium':
      return p.pseudo_equilibrium ?? '#059669';
    case 'fold_point':
      return p.fold_point ?? '#ea580c';
    default:
      return p.non_elementary;
  }
}

export function separatrixColor(seg: PolylineDto, p: ColorPalette): string {
  switch (seg.sep_kind) {
    case 'center_stable':
      return p.sep_center_stable;
    case 'center_unstable':
      return p.sep_center_unstable;
    case 'unstable':
      return p.sep_unstable;
    case 'stable':
      return p.sep_stable;
    default:
      return seg.stable === false ? p.sep_unstable : p.sep_stable;
  }
}

const MIN_SEG_DIST_SQ = 0.75 * 0.75;
const ARROW_CLIP_MARGIN = 40;
const ARROW_SPACING = 120;
const MAX_ARROWS_PER_SUBPATH = 64;

/** Liang–Barsky clip of a screen-space segment against `[minX, maxX] × [minY, maxY]`. */
function clipScreenSegment(
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  minX: number,
  maxX: number,
  minY: number,
  maxY: number,
): [number, number, number, number] | null {
  if (!Number.isFinite(x0) || !Number.isFinite(y0) || !Number.isFinite(x1) || !Number.isFinite(y1)) {
    return null;
  }
  const dx = x1 - x0;
  const dy = y1 - y0;
  let t0 = 0;
  let t1 = 1;

  const checks: [number, number][] = [
    [-dx, x0 - minX],
    [dx, maxX - x0],
    [-dy, y0 - minY],
    [dy, maxY - y0],
  ];
  for (let i = 0; i < 4; i++) {
    const p = checks[i][0];
    const q = checks[i][1];
    if (p === 0) {
      if (q < 0) return null;
    } else {
      const r = q / p;
      if (p < 0) {
        if (r > t1) return null;
        if (r > t0) t0 = r;
      } else {
        if (r < t0) return null;
        if (r < t1) t1 = r;
      }
    }
  }
  return [x0 + t0 * dx, y0 + t0 * dy, x0 + t1 * dx, y0 + t1 * dy];
}

function collectFlowArrowsForSubPath(
  subPts: number[],
  width: number,
  height: number,
  dirSign: number,
  arrowTips: number[],
): void {
  const numPts = subPts.length / 2;
  if (numPts < 2) return;

  const minX = -ARROW_CLIP_MARGIN;
  const maxX = width + ARROW_CLIP_MARGIN;
  const minY = -ARROW_CLIP_MARGIN;
  const maxY = height + ARROW_CLIP_MARGIN;

  // Store only clipped, visible segments matching `crates/p4-export/src/geometry.rs`.
  const visSegs: number[] = [];
  let totalLen = 0;
  for (let i = 2; i < subPts.length; i += 2) {
    const clipped = clipScreenSegment(
      subPts[i - 2],
      subPts[i - 1],
      subPts[i],
      subPts[i + 1],
      minX,
      maxX,
      minY,
      maxY,
    );
    if (!clipped) continue;
    const [cx0, cy0, cx1, cy1] = clipped;
    const segLen = Math.hypot(cx1 - cx0, cy1 - cy0);
    if (!Number.isFinite(segLen) || segLen < 1e-6) continue;
    visSegs.push(cx0, cy0, cx1, cy1, segLen);
    totalLen += segLen;
  }
  if (visSegs.length === 0 || !Number.isFinite(totalLen) || totalLen < 36) return;

  const targets: number[] = [];
  if (totalLen < ARROW_SPACING) {
    targets.push(totalLen * 0.5);
  } else {
    for (
      let d = ARROW_SPACING * 0.5;
      d < totalLen - 20 && targets.length < MAX_ARROWS_PER_SUBPATH;
      d += ARROW_SPACING
    ) {
      targets.push(d);
    }
  }

  let tIdx = 0;
  let accum = 0;
  for (let i = 0; i < visSegs.length && tIdx < targets.length; i += 5) {
    const x0 = visSegs[i];
    const y0 = visSegs[i + 1];
    const x1 = visSegs[i + 2];
    const y1 = visSegs[i + 3];
    const segLen = visSegs[i + 4];
    while (tIdx < targets.length && accum + segLen >= targets[tIdx]) {
      const f = (targets[tIdx] - accum) / segLen;
      const ax = x0 + f * (x1 - x0);
      const ay = y0 + f * (y1 - y0);
      if (ax >= -10 && ax <= width + 10 && ay >= -10 && ay <= height + 10) {
        const tx = ((x1 - x0) / segLen) * dirSign;
        const ty = ((y1 - y0) / segLen) * dirSign;
        arrowTips.push(ax, ay, tx, ty);
      }
      tIdx += 1;
    }
    accum += segLen;
  }
}

function appendDecimatedPolyline(
  ctx: CanvasRenderingContext2D,
  line: PolylineDto,
  width: number,
  height: number,
  halfW: number,
  halfH: number,
  camCx: number,
  camCy: number,
  camScale: number,
  subPts: number[] | null,
  arrowTips: number[] | null,
): boolean {
  const pts = line.points;
  if (pts.length < 2) return false;
  const collectArrows = subPts !== null && arrowTips !== null && pts.length >= 3;
  const dirSign = (line.flow_dir ?? 1) < 0 ? -1 : 1;

  let started = false;
  let moved = false;
  let hasPending = false;
  let drewSegment = false;
  let lastX = 0;
  let lastY = 0;
  let pendingX = 0;
  let pendingY = 0;

  const flushSubPath = () => {
    if (!started) return;
    if (hasPending) {
      if (!moved) {
        ctx.moveTo(lastX, lastY);
        moved = true;
      }
      ctx.lineTo(pendingX, pendingY);
      drewSegment = true;
      if (collectArrows) subPts.push(pendingX, pendingY);
    }
    if (collectArrows) {
      if (subPts.length >= 4) {
        collectFlowArrowsForSubPath(subPts, width, height, dirSign, arrowTips);
      }
      subPts.length = 0;
    }
    started = false;
    moved = false;
    hasPending = false;
  };

  for (let i = 0; i < pts.length; i++) {
    const pt = pts[i];
    const u = pt[0];
    const v = pt[1];
    if (!Number.isFinite(u) || !Number.isFinite(v)) {
      flushSubPath();
      continue;
    }
    const x = halfW + (u - camCx) * camScale;
    const y = halfH - (v - camCy) * camScale;
    if (!started) {
      lastX = x;
      lastY = y;
      started = true;
      moved = false;
      hasPending = false;
      if (collectArrows) subPts.push(x, y);
      continue;
    }
    const dx = x - lastX;
    const dy = y - lastY;
    if (dx * dx + dy * dy >= MIN_SEG_DIST_SQ) {
      if (!moved) {
        ctx.moveTo(lastX, lastY);
        moved = true;
      }
      ctx.lineTo(x, y);
      drewSegment = true;
      lastX = x;
      lastY = y;
      hasPending = false;
      if (collectArrows) subPts.push(x, y);
    } else {
      pendingX = x;
      pendingY = y;
      hasPending = true;
    }
  }
  flushSubPath();
  return drewSegment;
}

function drawBatchedPolylines(
  ctx: CanvasRenderingContext2D,
  lines: PolylineDto[],
  width: number,
  height: number,
  cam: Camera,
  color: string,
  lineWidth: number,
  dash?: number[],
  showArrows = false,
): void {
  if (lines.length === 0) return;
  const halfW = width / 2;
  const halfH = height / 2;
  const camCx = cam.cx;
  const camCy = cam.cy;
  const camScale = cam.scale;
  const subPts: number[] | null = showArrows ? [] : null;
  const arrowTips: number[] | null = showArrows ? [] : null;

  ctx.save();
  ctx.strokeStyle = color;
  ctx.lineWidth = lineWidth;
  ctx.lineJoin = 'round';
  ctx.lineCap = 'round';
  if (dash) ctx.setLineDash(dash);
  ctx.beginPath();
  let drewAny = false;
  for (let i = 0; i < lines.length; i++) {
    if (
      appendDecimatedPolyline(
        ctx,
        lines[i],
        width,
        height,
        halfW,
        halfH,
        camCx,
        camCy,
        camScale,
        subPts,
        arrowTips,
      )
    ) {
      drewAny = true;
    }
  }
  if (drewAny) {
    ctx.stroke();
  }

  if (arrowTips && arrowTips.length > 0) {
    const size = 5.5;
    ctx.fillStyle = color;
    ctx.beginPath();
    for (let i = 0; i < arrowTips.length; i += 4) {
      const ax = arrowTips[i];
      const ay = arrowTips[i + 1];
      const tx = arrowTips[i + 2];
      const ty = arrowTips[i + 3];
      const px = -ty;
      const py = tx;
      ctx.moveTo(ax + size * tx, ay + size * ty);
      ctx.lineTo(
        ax - 0.8 * size * tx + 0.55 * size * px,
        ay - 0.8 * size * ty + 0.55 * size * py,
      );
      ctx.lineTo(
        ax - 0.8 * size * tx - 0.55 * size * px,
        ay - 0.8 * size * ty - 0.55 * size * py,
      );
      ctx.closePath();
    }
    ctx.fill();
  }
  ctx.restore();
}

function drawDirectionField(
  ctx: CanvasRenderingContext2D,
  arrows: DirectionArrowDto[],
  width: number,
  height: number,
  cam: Camera,
  palette: ColorPalette,
): void {
  if (arrows.length === 0) return;
  const arrowLen = Math.max(
    9,
    Math.min(18, Math.min(width, height) / Math.max(12, Math.sqrt(arrows.length) * 2.1)),
  );
  const headLen = 3.5;
  const halfW = width / 2;
  const halfH = height / 2;
  const camCx = cam.cx;
  const camCy = cam.cy;
  const camScale = cam.scale;

  // Batch all shafts into one stroke() call and all heads into one fill() call.
  const tips: number[] = [];
  ctx.save();
  ctx.strokeStyle = palette.foreground;
  ctx.fillStyle = palette.foreground;
  ctx.globalAlpha = 0.36;
  ctx.lineWidth = 1.1;
  ctx.lineCap = 'round';
  ctx.beginPath();
  for (let i = 0; i < arrows.length; i++) {
    const a = arrows[i];
    const [u, v] = a.pos;
    const [dx, dy] = a.dir;
    if (!Number.isFinite(u) || !Number.isFinite(v) || !Number.isFinite(dx) || !Number.isFinite(dy)) {
      continue;
    }
    const sx = halfW + (u - camCx) * camScale;
    const sy = halfH - (v - camCy) * camScale;
    if (sx < -20 || sx > width + 20 || sy < -20 || sy > height + 20) continue;
    // Note: screen y points downward while world v points upward
    const ndx = dx;
    const ndy = -dy;
    const x0 = sx - 0.5 * arrowLen * ndx;
    const y0 = sy - 0.5 * arrowLen * ndy;
    const x1 = sx + 0.5 * arrowLen * ndx;
    const y1 = sy + 0.5 * arrowLen * ndy;
    ctx.moveTo(x0, y0);
    ctx.lineTo(x1, y1);
    tips.push(x1, y1, ndx, ndy);
  }
  ctx.stroke();

  if (tips.length > 0) {
    ctx.beginPath();
    for (let i = 0; i < tips.length; i += 4) {
      const x1 = tips[i];
      const y1 = tips[i + 1];
      const ndx = tips[i + 2];
      const ndy = tips[i + 3];
      const px = -ndy;
      const py = ndx;
      ctx.moveTo(x1, y1);
      ctx.lineTo(
        x1 - headLen * ndx + 0.55 * headLen * px,
        y1 - headLen * ndy + 0.55 * headLen * py,
      );
      ctx.lineTo(
        x1 - headLen * ndx - 0.55 * headLen * px,
        y1 - headLen * ndy - 0.55 * headLen * py,
      );
      ctx.closePath();
    }
    ctx.fill();
  }
  ctx.restore();
}

function drawSingularity(
  ctx: CanvasRenderingContext2D,
  s: SingularityDto,
  width: number,
  height: number,
  cam: Camera,
  palette: ColorPalette,
): void {
  if (!s.view_pos) return;
  const [u, v] = s.view_pos;
  if (!Number.isFinite(u) || !Number.isFinite(v)) return;
  const [x, y] = worldToScreen(u, v, width, height, cam);
  const color = singularityColor(s, palette);
  const shape = singularityShape(s.kind);
  const r = 5;

  ctx.save();
  ctx.fillStyle = color;
  ctx.strokeStyle = color;
  ctx.lineWidth = 2;

  if (shape === 'square') {
    ctx.fillRect(x - r, y - r, r * 2, r * 2);
  } else if (shape === 'diamond') {
    ctx.beginPath();
    ctx.moveTo(x, y - r - 1);
    ctx.lineTo(x + r + 1, y);
    ctx.lineTo(x, y + r + 1);
    ctx.lineTo(x - r - 1, y);
    ctx.closePath();
    ctx.fill();
  } else if (shape === 'triangle') {
    ctx.beginPath();
    ctx.moveTo(x, y - r - 1);
    ctx.lineTo(x + r + 1, y + r);
    ctx.lineTo(x - r - 1, y + r);
    ctx.closePath();
    ctx.fill();
  } else if (shape === 'ring_dot') {
    ctx.beginPath();
    ctx.arc(x, y, r + 2, 0, Math.PI * 2);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(x, y, r - 2, 0, Math.PI * 2);
    ctx.fill();
  } else if (shape === 'hollow_diamond') {
    ctx.fillStyle = palette.background;
    ctx.beginPath();
    ctx.moveTo(x, y - r - 1);
    ctx.lineTo(x + r + 1, y);
    ctx.lineTo(x, y + r + 1);
    ctx.lineTo(x - r - 1, y);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  } else {
    ctx.beginPath();
    ctx.moveTo(x - r, y - r);
    ctx.lineTo(x + r, y + r);
    ctx.moveTo(x + r, y - r);
    ctx.lineTo(x - r, y + r);
    ctx.stroke();
  }
  ctx.restore();
}

function drawFrame(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  cam: Camera,
  scene: SceneData,
): void {
  const { palette, view, study } = scene;
  ctx.save();
  ctx.strokeStyle = palette.foreground;
  ctx.fillStyle = palette.foreground;
  ctx.globalAlpha = 0.2;
  ctx.lineWidth = 1;

  // Coordinate axes
  const [ox, oy] = worldToScreen(0, 0, width, height, cam);
  ctx.beginPath();
  ctx.moveTo(0, oy);
  ctx.lineTo(width, oy);
  ctx.moveTo(ox, 0);
  ctx.lineTo(ox, height);
  ctx.stroke();

  if (view.kind === 'disc') {
    if (study?.sing_inf) {
      ctx.strokeStyle = palette.degenerate_inf ?? palette.gcf;
      ctx.globalAlpha = 1.0;
      ctx.lineWidth = 2.2;
    } else {
      ctx.strokeStyle = palette.foreground;
      ctx.globalAlpha = 0.85;
      ctx.lineWidth = 1.6;
    }
    ctx.beginPath();
    ctx.arc(ox, oy, cam.scale, 0, Math.PI * 2);
    ctx.stroke();

    // Poincaré–Lyapunov inner annulus ring when (p, q) != (1, 1) (PL_ANNULUS_RADIUS = 0.25)
    if (study && (study.p !== 1 || study.q !== 1)) {
      ctx.strokeStyle = palette.foreground;
      ctx.globalAlpha = 0.35;
      ctx.lineWidth = 1;
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.arc(ox, oy, cam.scale * 0.25, 0, Math.PI * 2);
      ctx.stroke();
      ctx.setLineDash([]);
    }
  } else if (view.kind === 'plane') {
    ctx.globalAlpha = 0.45;
    ctx.font = '11px ui-monospace, SFMono-Regular, Menlo, monospace';
    const [x0, y0] = screenToWorld(0, height, width, height, cam);
    const [x1, y1] = screenToWorld(width, 0, width, height, cam);
    const span = Math.max(x1 - x0, y1 - y0);
    const rawStep = span / 8;
    const mag = Math.pow(10, Math.floor(Math.log10(Math.max(1e-9, rawStep))));
    const step = rawStep / mag >= 5 ? 5 * mag : rawStep / mag >= 2 ? 2 * mag : mag;
    for (let t = Math.ceil(x0 / step) * step; t <= x1; t += step) {
      const [sx] = worldToScreen(t, 0, width, height, cam);
      ctx.beginPath();
      ctx.moveTo(sx, oy - 3);
      ctx.lineTo(sx, oy + 3);
      ctx.stroke();
      if (Math.abs(t) > step * 0.1) {
        ctx.fillText(Number(t.toPrecision(3)).toString(), sx + 2, oy + 12);
      }
    }
    for (let t = Math.ceil(y0 / step) * step; t <= y1; t += step) {
      const [, sy] = worldToScreen(0, t, width, height, cam);
      ctx.beginPath();
      ctx.moveTo(ox - 3, sy);
      ctx.lineTo(ox + 3, sy);
      ctx.stroke();
      if (Math.abs(t) > step * 0.1) {
        ctx.fillText(Number(t.toPrecision(3)).toString(), ox + 5, sy - 2);
      }
    }
  }
  ctx.restore();
}

export function renderScene(
  ctx: CanvasRenderingContext2D,
  width: number,
  height: number,
  cam: Camera,
  scene: SceneData,
): void {
  const { palette, study } = scene;
  ctx.save();
  ctx.fillStyle = palette.background;
  ctx.fillRect(0, 0, width, height);

  drawFrame(ctx, width, height, cam, scene);

  if (scene.directionField && scene.directionField.length > 0) {
    drawDirectionField(ctx, scene.directionField, width, height, cam, palette);
  }

  if (study) {
    drawBatchedPolylines(ctx, study.gcf_curves, width, height, cam, palette.gcf, 1.5, [6, 4]);
    if (study.separating_curves.length > 0) {
      const regular: PolylineDto[] = [];
      const escaping: PolylineDto[] = [];
      const sliding: PolylineDto[] = [];
      for (const c of study.separating_curves) {
        if (c.filippov_mode === 'sliding') {
          sliding.push(c);
        } else if (c.filippov_mode === 'escaping') {
          escaping.push(c);
        } else {
          regular.push(c);
        }
      }
      drawBatchedPolylines(ctx, regular, width, height, cam, palette.separating_curve, 1.8, [6, 4]);
      drawBatchedPolylines(
        ctx,
        escaping,
        width,
        height,
        cam,
        palette.filippov_escaping ?? '#be185d',
        2.6,
        [2, 4],
      );
      drawBatchedPolylines(
        ctx,
        sliding,
        width,
        height,
        cam,
        palette.filippov_sliding ?? '#d97706',
        3.0,
      );
    }
  }

  drawBatchedPolylines(ctx, scene.arbitraryCurves, width, height, cam, palette.arbitrary_curve, 1.5);
  drawBatchedPolylines(ctx, scene.isoclines, width, height, cam, palette.isocline, 1.2, [3, 3]);

  const showArrows = scene.showFlowArrows !== false;
  if (scene.orbits.length > 0) {
    const orbitSegs: PolylineDto[] = [];
    for (const orb of scene.orbits) {
      for (const seg of orb.segments) {
        orbitSegs.push(seg);
      }
    }
    drawBatchedPolylines(
      ctx,
      orbitSegs,
      width,
      height,
      cam,
      palette.orbit,
      1.5,
      undefined,
      showArrows,
    );
  }
  if (scene.separatrices.length > 0) {
    const sepStable: PolylineDto[] = [];
    const sepUnstable: PolylineDto[] = [];
    const sepCenterStable: PolylineDto[] = [];
    const sepCenterUnstable: PolylineDto[] = [];
    const sepSelected: PolylineDto[] = [];
    for (let idx = 0; idx < scene.separatrices.length; idx += 1) {
      const sep = scene.separatrices[idx];
      if (scene.selectedSeparatrixIndex === idx) {
        for (const seg of sep.segments) sepSelected.push(seg);
        continue;
      }
      for (const seg of sep.segments) {
        if (seg.sep_kind === 'center_stable') {
          sepCenterStable.push(seg);
        } else if (seg.sep_kind === 'center_unstable') {
          sepCenterUnstable.push(seg);
        } else if (seg.sep_kind === 'unstable' || (seg.sep_kind == null && seg.stable === false)) {
          sepUnstable.push(seg);
        } else {
          sepStable.push(seg);
        }
      }
    }
    drawBatchedPolylines(
      ctx,
      sepStable,
      width,
      height,
      cam,
      palette.sep_stable,
      1.8,
      undefined,
      showArrows,
    );
    drawBatchedPolylines(
      ctx,
      sepUnstable,
      width,
      height,
      cam,
      palette.sep_unstable,
      1.8,
      undefined,
      showArrows,
    );
    drawBatchedPolylines(
      ctx,
      sepCenterStable,
      width,
      height,
      cam,
      palette.sep_center_stable,
      1.8,
      undefined,
      showArrows,
    );
    drawBatchedPolylines(
      ctx,
      sepCenterUnstable,
      width,
      height,
      cam,
      palette.sep_center_unstable,
      1.8,
      undefined,
      showArrows,
    );
    drawBatchedPolylines(
      ctx,
      sepSelected,
      width,
      height,
      cam,
      palette.selected_sep ?? '#ca8a04',
      2.4,
      undefined,
      showArrows,
    );
  }
  if (scene.limitCycles.length > 0) {
    const lcStable: PolylineDto[] = [];
    const lcUnstable: PolylineDto[] = [];
    for (const lc of scene.limitCycles) {
      const bucket = lc.stability === 'unstable' ? lcUnstable : lcStable;
      for (const seg of lc.orbit.segments) {
        bucket.push(seg);
      }
    }
    drawBatchedPolylines(
      ctx,
      lcStable,
      width,
      height,
      cam,
      palette.limit_cycle_stable,
      2.4,
      undefined,
      showArrows,
    );
    drawBatchedPolylines(
      ctx,
      lcUnstable,
      width,
      height,
      cam,
      palette.limit_cycle_unstable,
      2.4,
      undefined,
      showArrows,
    );
  }

  if (scene.lcDraftPoint) {
    const [u, v] = scene.lcDraftPoint;
    const [sx, sy] = worldToScreen(u, v, width, height, cam);
    ctx.save();
    ctx.strokeStyle = palette.limit_cycle_stable;
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(sx, sy, 5, 0, Math.PI * 2);
    ctx.stroke();
    ctx.restore();
  }

  if (scene.connections && scene.connections.length > 0) {
    ctx.save();
    ctx.setLineDash([4, 3]);
    ctx.lineWidth = 2;
    for (const c of scene.connections) {
      if (!c.view_pos) continue;
      const [u, v] = c.view_pos;
      if (!Number.isFinite(u) || !Number.isFinite(v)) continue;
      const [sx, sy] = worldToScreen(u, v, width, height, cam);
      ctx.strokeStyle = c.kind === 'homoclinic' ? '#9333ea' : '#0284c7';
      ctx.beginPath();
      ctx.arc(sx, sy, 10, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.restore();
  }

  if (study) {
    for (const s of study.singularities) {
      drawSingularity(ctx, s, width, height, cam, palette);
    }
    if (scene.highlightedSingularityIndex != null) {
      const target = study.singularities.find(
        (s) => s.index === scene.highlightedSingularityIndex,
      );
      if (target?.view_pos && Number.isFinite(target.view_pos[0]) && Number.isFinite(target.view_pos[1])) {
        const [sx, sy] = worldToScreen(target.view_pos[0], target.view_pos[1], width, height, cam);
        const color = singularityColor(target, palette);
        ctx.save();
        ctx.strokeStyle = palette.foreground;
        ctx.globalAlpha = 0.35;
        ctx.lineWidth = 4;
        ctx.beginPath();
        ctx.arc(sx, sy, 12, 0, Math.PI * 2);
        ctx.stroke();
        ctx.strokeStyle = color;
        ctx.globalAlpha = 1;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(sx, sy, 11, 0, Math.PI * 2);
        ctx.stroke();
        ctx.restore();
      }
    }
  }

  ctx.restore();
}
