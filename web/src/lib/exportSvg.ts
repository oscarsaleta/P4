import {
  renderScene,
  separatrixColor,
  singularityColor,
  singularityShape,
  worldToScreen,
  type Camera,
  type SceneData,
} from './renderer';
import type { PolylineDto, SingularityDto } from './types';

function escapeXml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function fmt(n: number): string {
  return Number.isFinite(n) ? n.toFixed(2) : '0';
}

function polylinePath(
  line: PolylineDto,
  width: number,
  height: number,
  cam: Camera,
): string | null {
  if (line.points.length < 2) return null;
  const parts: string[] = [];
  let penDown = false;
  for (const [u, v] of line.points) {
    if (!Number.isFinite(u) || !Number.isFinite(v)) {
      penDown = false;
      continue;
    }
    const [x, y] = worldToScreen(u, v, width, height, cam);
    parts.push(`${penDown ? 'L' : 'M'}${fmt(x)},${fmt(y)}`);
    penDown = true;
  }
  return parts.length > 0 ? parts.join(' ') : null;
}

function singularitySvg(
  s: SingularityDto,
  width: number,
  height: number,
  cam: Camera,
  scene: SceneData,
): string {
  if (!s.view_pos) return '';
  const [u, v] = s.view_pos;
  if (!Number.isFinite(u) || !Number.isFinite(v)) return '';
  const [x, y] = worldToScreen(u, v, width, height, cam);
  const color = escapeXml(singularityColor(s, scene.palette));
  const shape = singularityShape(s.kind);
  const r = 5;

  if (shape === 'square') {
    return `<rect x="${fmt(x - r)}" y="${fmt(y - r)}" width="${r * 2}" height="${r * 2}" fill="${color}" />`;
  }
  if (shape === 'diamond') {
    const pts = `${fmt(x)},${fmt(y - r - 1)} ${fmt(x + r + 1)},${fmt(y)} ${fmt(x)},${fmt(y + r + 1)} ${fmt(x - r - 1)},${fmt(y)}`;
    return `<polygon points="${pts}" fill="${color}" />`;
  }
  if (shape === 'triangle') {
    const pts = `${fmt(x)},${fmt(y - r - 1)} ${fmt(x + r + 1)},${fmt(y + r)} ${fmt(x - r - 1)},${fmt(y + r)}`;
    return `<polygon points="${pts}" fill="${color}" />`;
  }
  if (shape === 'ring_dot') {
    return (
      `<circle cx="${fmt(x)}" cy="${fmt(y)}" r="${r + 2}" fill="none" stroke="${color}" stroke-width="2" />` +
      `<circle cx="${fmt(x)}" cy="${fmt(y)}" r="${r - 2}" fill="${color}" />`
    );
  }
  if (shape === 'hollow_diamond') {
    const pts = `${fmt(x)},${fmt(y - r - 1)} ${fmt(x + r + 1)},${fmt(y)} ${fmt(x)},${fmt(y + r + 1)} ${fmt(x - r - 1)},${fmt(y)}`;
    return `<polygon points="${pts}" fill="${escapeXml(scene.palette.background)}" stroke="${color}" stroke-width="2" />`;
  }
  return `<path d="M${fmt(x - r)},${fmt(y - r)} L${fmt(x + r)},${fmt(y + r)} M${fmt(x + r)},${fmt(y - r)} L${fmt(x - r)},${fmt(y + r)}" stroke="${color}" stroke-width="2" stroke-linecap="round" />`;
}

function flowArrowsSvg(
  line: PolylineDto,
  width: number,
  height: number,
  cam: Camera,
  color: string,
): string {
  if (line.points.length < 3) return '';
  const dirSign = (line.flow_dir ?? 1) < 0 ? -1 : 1;
  const pts: [number, number][] = [];
  for (const [u, v] of line.points) {
    if (!Number.isFinite(u) || !Number.isFinite(v)) continue;
    pts.push(worldToScreen(u, v, width, height, cam));
  }
  if (pts.length < 3) return '';
  let totalLen = 0;
  for (let i = 1; i < pts.length; i++) {
    totalLen += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
  }
  if (totalLen < 36) return '';
  const spacing = 120;
  const targets: number[] = [];
  if (totalLen < spacing) {
    targets.push(totalLen * 0.5);
  } else {
    for (let d = spacing * 0.5; d < totalLen - 20; d += spacing) {
      targets.push(d);
    }
  }
  const c = escapeXml(color);
  const parts: string[] = [];
  let tIdx = 0;
  let accum = 0;
  const size = 5.5;
  for (let i = 1; i < pts.length && tIdx < targets.length; i++) {
    const x0 = pts[i - 1][0];
    const y0 = pts[i - 1][1];
    const x1 = pts[i][0];
    const y1 = pts[i][1];
    const segLen = Math.hypot(x1 - x0, y1 - y0);
    if (segLen < 1e-6) continue;
    while (tIdx < targets.length && accum + segLen >= targets[tIdx]) {
      const f = (targets[tIdx] - accum) / segLen;
      const ax = x0 + f * (x1 - x0);
      const ay = y0 + f * (y1 - y0);
      const tx = ((x1 - x0) / segLen) * dirSign;
      const ty = ((y1 - y0) / segLen) * dirSign;
      const px = -ty;
      const py = tx;
      const p1 = `${fmt(ax + size * tx)},${fmt(ay + size * ty)}`;
      const p2 = `${fmt(ax - 0.8 * size * tx + 0.55 * size * px)},${fmt(ay - 0.8 * size * ty + 0.55 * size * py)}`;
      const p3 = `${fmt(ax - 0.8 * size * tx - 0.55 * size * px)},${fmt(ay - 0.8 * size * ty - 0.55 * size * py)}`;
      parts.push(`<polygon points="${p1} ${p2} ${p3}" fill="${c}" />`);
      tIdx += 1;
    }
    accum += segLen;
  }
  return parts.join('\n');
}

/**
 * Generate a self-contained vector SVG matching the Canvas 2D phase portrait.
 */
export function sceneToSvg(
  scene: SceneData,
  width: number,
  height: number,
  cam: Camera,
  includeLegend = false,
): string {
  const w = Math.max(100, Math.round(width));
  const h = Math.max(100, Math.round(height));
  const legendH = includeLegend ? 38 : 0;
  const totalH = h + legendH;
  const { palette, view, study } = scene;
  const bg = escapeXml(palette.background);
  const fg = escapeXml(palette.foreground);

  const body: string[] = [];
  body.push(`<rect x="0" y="0" width="${w}" height="${totalH}" fill="${bg}" />`);
  body.push(`<g clip-path="url(#p4-clip)">`);

  // Coordinate axes
  const [ox, oy] = worldToScreen(0, 0, w, h, cam);
  body.push(
    `<g stroke="${fg}" stroke-opacity="0.2" stroke-width="1">` +
      `<line x1="0" y1="${fmt(oy)}" x2="${w}" y2="${fmt(oy)}" />` +
      `<line x1="${fmt(ox)}" y1="0" x2="${fmt(ox)}" y2="${h}" />` +
      `</g>`,
  );

  // Poincaré disc boundary / PL inner annulus
  if (view.kind === 'disc') {
    const discStroke = study?.sing_inf
      ? escapeXml(palette.degenerate_inf ?? palette.gcf)
      : fg;
    const discOpacity = study?.sing_inf ? '1' : '0.85';
    const discWidth = study?.sing_inf ? '2.2' : '1.6';
    body.push(
      `<circle cx="${fmt(ox)}" cy="${fmt(oy)}" r="${fmt(cam.scale)}" fill="none" stroke="${discStroke}" stroke-opacity="${discOpacity}" stroke-width="${discWidth}" />`,
    );
    if (study && (study.p !== 1 || study.q !== 1)) {
      body.push(
        `<circle cx="${fmt(ox)}" cy="${fmt(oy)}" r="${fmt(cam.scale * 0.25)}" fill="none" stroke="${fg}" stroke-opacity="0.35" stroke-width="1" stroke-dasharray="4 4" />`,
      );
    }
  }

  const emitLine = (line: PolylineDto, color: string, sw: number, dash?: string) => {
    const d = polylinePath(line, w, h, cam);
    if (!d) return;
    const da = dash ? ` stroke-dasharray="${dash}"` : '';
    body.push(
      `<path d="${d}" fill="none" stroke="${escapeXml(color)}" stroke-width="${sw}" stroke-linejoin="round" stroke-linecap="round"${da} />`,
    );
  };

  if (scene.directionField && scene.directionField.length > 0) {
    const arrowLen = Math.max(9, Math.min(18, Math.min(w, h) / Math.max(12, Math.sqrt(scene.directionField.length) * 2.1)));
    const headLen = 3.5;
    body.push(`<g stroke="${fg}" fill="${fg}" stroke-opacity="0.36" fill-opacity="0.36" stroke-width="1.1" stroke-linecap="round">`);
    for (const a of scene.directionField) {
      const [u, v] = a.pos;
      const [dx, dy] = a.dir;
      if (!Number.isFinite(u) || !Number.isFinite(v) || !Number.isFinite(dx) || !Number.isFinite(dy)) continue;
      const [sx, sy] = worldToScreen(u, v, w, h, cam);
      const ndx = dx;
      const ndy = -dy;
      const x0 = sx - 0.5 * arrowLen * ndx;
      const y0 = sy - 0.5 * arrowLen * ndy;
      const x1 = sx + 0.5 * arrowLen * ndx;
      const y1 = sy + 0.5 * arrowLen * ndy;
      const px = -ndy;
      const py = ndx;
      body.push(`<line x1="${fmt(x0)}" y1="${fmt(y0)}" x2="${fmt(x1)}" y2="${fmt(y1)}" />`);
      const h1 = `${fmt(x1)},${fmt(y1)}`;
      const h2 = `${fmt(x1 - headLen * ndx + 0.55 * headLen * px)},${fmt(y1 - headLen * ndy + 0.55 * headLen * py)}`;
      const h3 = `${fmt(x1 - headLen * ndx - 0.55 * headLen * px)},${fmt(y1 - headLen * ndy - 0.55 * headLen * py)}`;
      body.push(`<polygon points="${h1} ${h2} ${h3}" stroke="none" />`);
    }
    body.push(`</g>`);
  }

  if (study) {
    for (const c of study.gcf_curves) emitLine(c, palette.gcf, 1.5, '6 4');
    for (const c of study.separating_curves) {
      if (c.filippov_mode === 'sliding') {
        emitLine(c, palette.filippov_sliding ?? '#d97706', 3.0);
      } else if (c.filippov_mode === 'escaping') {
        emitLine(c, palette.filippov_escaping ?? '#be185d', 2.6, '2 4');
      } else {
        emitLine(c, palette.separating_curve, 1.8, '6 4');
      }
    }
  }
  for (const c of scene.arbitraryCurves) emitLine(c, palette.arbitrary_curve, 1.5);
  for (const c of scene.isoclines) emitLine(c, palette.isocline, 1.2, '3 3');
  const showArrows = scene.showFlowArrows !== false;
  for (const orb of scene.orbits) {
    for (const seg of orb.segments) {
      emitLine(seg, palette.orbit, 1.5);
      if (showArrows) {
        const fa = flowArrowsSvg(seg, w, h, cam, palette.orbit);
        if (fa) body.push(fa);
      }
    }
  }
  for (const sep of scene.separatrices) {
    for (const seg of sep.segments) {
      const col = separatrixColor(seg, palette);
      emitLine(seg, col, 1.8);
      if (showArrows) {
        const fa = flowArrowsSvg(seg, w, h, cam, col);
        if (fa) body.push(fa);
      }
    }
  }
  for (const lc of scene.limitCycles) {
    const col =
      lc.stability === 'unstable' ? palette.limit_cycle_unstable : palette.limit_cycle_stable;
    for (const seg of lc.orbit.segments) {
      emitLine(seg, col, 2.4);
      if (showArrows) {
        const fa = flowArrowsSvg(seg, w, h, cam, col);
        if (fa) body.push(fa);
      }
    }
  }

  if (scene.connections && scene.connections.length > 0) {
    for (const c of scene.connections) {
      if (!c.view_pos) continue;
      const [u, v] = c.view_pos;
      if (!Number.isFinite(u) || !Number.isFinite(v)) continue;
      const [sx, sy] = worldToScreen(u, v, w, h, cam);
      const col = c.kind === 'homoclinic' ? '#9333ea' : '#0284c7';
      body.push(
        `<circle cx="${fmt(sx)}" cy="${fmt(sy)}" r="10" fill="none" stroke="${col}" stroke-width="2" stroke-dasharray="4 3" />`,
      );
    }
  }

  if (study) {
    for (const s of study.singularities) {
      const el = singularitySvg(s, w, h, cam, scene);
      if (el) body.push(el);
    }
  }

  body.push(`</g>`);

  if (includeLegend) {
    const ly = h + 22;
    const entries: { label: string; color: string; kind: string }[] = [
      { label: 'Saddle', color: palette.saddle, kind: 'sq' },
      { label: 'Node (+)', color: palette.node_unstable, kind: 'sq' },
      { label: 'Node (-)', color: palette.node_stable, kind: 'sq' },
      { label: 'Focus', color: palette.focus_stable, kind: 'dm' },
      { label: 'Center', color: palette.center, kind: 'dm' },
      { label: 'Semi-elem.', color: palette.semi_elementary, kind: 'tr' },
      { label: 'Non-elem.', color: palette.non_elementary, kind: 'x' },
      { label: 'Orbit', color: palette.orbit, kind: 'ln' },
      ...(study?.sing_inf
        ? [{ label: 'Sing. at ∞', color: palette.degenerate_inf ?? palette.gcf, kind: 'ln' }]
        : []),
    ];
    let x = 14;
    body.push(
      `<line x1="0" y1="${h}" x2="${w}" y2="${h}" stroke="${fg}" stroke-opacity="0.18" stroke-width="1" />`,
    );
    body.push(`<g font-family="system-ui, sans-serif" font-size="11" fill="${fg}">`);
    for (const e of entries) {
      const c = escapeXml(e.color);
      if (e.kind === 'sq') {
        body.push(`<rect x="${x}" y="${ly - 8}" width="8" height="8" fill="${c}" />`);
      } else if (e.kind === 'dm') {
        body.push(
          `<polygon points="${x + 4},${ly - 9} ${x + 9},${ly - 4} ${x + 4},${ly + 1} ${x - 1},${ly - 4}" fill="${c}" />`,
        );
      } else if (e.kind === 'tr') {
        body.push(
          `<polygon points="${x + 4},${ly - 9} ${x + 9},${ly} ${x - 1},${ly}" fill="${c}" />`,
        );
      } else if (e.kind === 'x') {
        body.push(
          `<path d="M${x},${ly - 8} L${x + 8},${ly} M${x + 8},${ly - 8} L${x},${ly}" stroke="${c}" stroke-width="1.8" />`,
        );
      } else {
        body.push(
          `<line x1="${x}" y1="${ly - 4}" x2="${x + 12}" y2="${ly - 4}" stroke="${c}" stroke-width="2" />`,
        );
      }
      body.push(`<text x="${x + 14}" y="${ly}">${escapeXml(e.label)}</text>`);
      x += 18 + e.label.length * 6.5 + 10;
    }
    body.push(`</g>`);
  }

  return (
    `<?xml version="1.0" encoding="UTF-8"?>\n` +
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${totalH}" width="${w}" height="${totalH}">\n` +
    `<defs><clipPath id="p4-clip"><rect x="0" y="0" width="${w}" height="${h}" /></clipPath></defs>\n` +
    body.join('\n') +
    `\n</svg>\n`
  );
}

/**
 * Render the scene onto an offscreen canvas at `scale` (1x, 2x, 3x) and export as PNG.
 */
export function exportCanvasPng(
  scene: SceneData,
  width: number,
  height: number,
  cam: Camera,
  scale = 2,
): Promise<Blob> {
  const s = Math.max(1, Math.min(4, Math.round(scale)));
  const w = Math.max(100, Math.round(width));
  const h = Math.max(100, Math.round(height));
  const canvas = document.createElement('canvas');
  canvas.width = w * s;
  canvas.height = h * s;
  const ctx = canvas.getContext('2d');
  if (!ctx) return Promise.reject(new Error('Canvas 2D context unavailable'));
  ctx.setTransform(s, 0, 0, s, 0, 0);
  renderScene(ctx, w, h, cam, scene);
  return new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((blob) => {
      if (blob) resolve(blob);
      else reject(new Error('Failed to encode PNG'));
    }, 'image/png');
  });
}

interface TauriInternals {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
}

function getTauriInternals(): TauriInternals | undefined {
  if (typeof window === 'undefined') return undefined;
  return (window as unknown as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
}

export async function triggerDownload(blob: Blob, filename: string): Promise<void> {
  const tauri = getTauriInternals();
  if (tauri?.invoke) {
    const bytes = Array.from(new Uint8Array(await blob.arrayBuffer()));
    await tauri.invoke('save_file', { filename, bytes });
    return;
  }

  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
