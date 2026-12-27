import { describe, expect, it, vi } from 'vitest';
import {
  defaultCamera,
  findHoveredSingularity,
  renderScene,
  screenToWorld,
  separatrixColor,
  singularityColor,
  singularityShape,
  viewToR2,
  worldToScreen,
} from './renderer';
import { defaultPalette, defaultProject, type SingularityDto } from './types';

describe('renderer geometry', () => {
  it('round-trips worldToScreen and screenToWorld', () => {
    const view = defaultProject().view;
    const cam = defaultCamera(800, 600, view);
    const [sx, sy] = worldToScreen(0.25, -0.5, 800, 600, cam);
    const [u, v] = screenToWorld(sx, sy, 800, 600, cam);
    expect(u).toBeCloseTo(0.25, 10);
    expect(v).toBeCloseTo(-0.5, 10);
  });

  it('inverts disc viewToR2 matching p4-ode stereographic and orthographic projections', () => {
    const view = defaultProject().view;
    expect(viewToR2(0, 0, view)).toEqual([0, 0]);
    // projection = -1: x = 2u / (1 - r^2)
    const stereo = viewToR2(0.5, 0, { ...view, projection: -1 });
    expect(stereo).not.toBeNull();
    expect(stereo![0]).toBeCloseTo((2 * 0.5) / (1 - 0.25), 10);
    expect(stereo![1]).toBeCloseTo(0, 10);
    // projection = 0: x = u / sqrt(1 - r^2)
    const ortho = viewToR2(0.6, 0, { ...view, projection: 0 });
    expect(ortho).not.toBeNull();
    expect(ortho![0]).toBeCloseTo(0.6 / Math.sqrt(1 - 0.36), 10);
    expect(viewToR2(1.0, 0, view)).toBeNull();
    // Positive projection pole must be rejected
    expect(viewToR2(0.2, 0.2, { ...view, projection: 0.5 })).toBeNull();

    // Poincaré-Lyapunov (p=2, q=1) inner disk & outer annulus inverse
    const plInner = viewToR2(0.2, 0, view, 2, 1);
    expect(plInner).not.toBeNull();
    expect(plInner![0]).toBeCloseTo(0.8, 10);
    expect(plInner![1]).toBeCloseTo(0, 10);
    const plOuter = viewToR2(0.625, 0, view, 2, 1);
    expect(plOuter).not.toBeNull();
    expect(plOuter![0]).toBeCloseTo(4.0, 10);
    expect(plOuter![1]).toBeCloseTo(0, 10);

    // Directional infinity chart inverses (u1, v1, u2, v2)
    expect(viewToR2(0.5, 0.2, { ...view, kind: 'u1' })).toEqual([5, 2.5]);
    expect(viewToR2(0.5, 0.2, { ...view, kind: 'v1' })).toEqual([-5, 2.5]);
    expect(viewToR2(0.5, 0.2, { ...view, kind: 'u2' })).toEqual([2.5, 5]);
    expect(viewToR2(0.5, 0.2, { ...view, kind: 'v2' })).toEqual([2.5, -5]);
    expect(viewToR2(0.5, 0, { ...view, kind: 'u1' })).toBeNull();
  });

  it('maps singularity kinds to legacy shapes and colors', () => {
    const pal = defaultPalette();
    expect(singularityShape('saddle')).toBe('square');
    expect(singularityShape('node')).toBe('square');
    expect(singularityShape('strong_focus')).toBe('diamond');
    expect(singularityShape('weak_focus')).toBe('diamond');
    expect(singularityShape('center')).toBe('diamond');
    expect(singularityShape('semi_elementary')).toBe('triangle');
    expect(singularityShape('pseudo_equilibrium')).toBe('ring_dot');
    expect(singularityShape('fold_point')).toBe('hollow_diamond');
    expect(singularityShape('non_elementary')).toBe('cross');

    const saddle: SingularityDto = {
      index: 0,
      kind: 'saddle',
      label: 'saddle',
      chart: 'R2',
      x0: 0,
      y0: 0,
      view_pos: [0, 0],
      stability: null,
      weakness_order: null,
      center_reason: null,
      pb_index: null,
      stype1: null,
      is_infinite: false,
    };
    expect(singularityColor(saddle, pal)).toBe(pal.saddle);
  });

  it('renders a scene into a mock 2D context without throwing', () => {
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arc: vi.fn(),
      stroke: vi.fn(),
      fill: vi.fn(),
      closePath: vi.fn(),
      setLineDash: vi.fn(),
      fillText: vi.fn(),
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      lineJoin: 'round',
      lineCap: 'round',
      globalAlpha: 1,
      font: '',
    } as unknown as CanvasRenderingContext2D;

    const proj = defaultProject();
    const cam = defaultCamera(400, 400, proj.view);
    renderScene(ctx, 400, 400, cam, {
      study: {
        singularities: [
          {
            index: 0,
            kind: 'saddle',
            label: 'Saddle',
            chart: 'R2',
            x0: 0,
            y0: 0,
            view_pos: [0, 0],
            stability: null,
            weakness_order: null,
            center_reason: null,
            pb_index: null,
            stype1: null,
            is_infinite: false,
          },
        ],
        gcf_curves: [],
        separating_curves: [],
        fin_log: '',
        inf_log: '',
        used_numeric_constants: false,
        sing_inf: false,
        p: 1,
        q: 1,
      },
      orbits: [],
      separatrices: [],
      arbitraryCurves: [],
      isoclines: [],
      limitCycles: [],
      view: proj.view,
      palette: proj.colors,
      directionField: [{ pos: [0.2, 0.2], dir: [1, 0] }],
      showFlowArrows: true,
    });
    expect(ctx.fillRect).toHaveBeenCalledTimes(2); // background + saddle square
    expect(ctx.arc).toHaveBeenCalledTimes(1); // Poincaré circle
    expect(ctx.fill).toHaveBeenCalledTimes(1); // direction-field arrowhead
  });

  it('finds hovered singularity within hit radius and renders highlight halo', () => {
    const view = defaultProject().view;
    const cam = defaultCamera(400, 400, view);
    const sings: SingularityDto[] = [
      {
        index: 0,
        kind: 'saddle',
        label: 'origin',
        chart: 'R2',
        x0: 0,
        y0: 0,
        view_pos: [0, 0],
        stability: null,
        weakness_order: null,
        center_reason: null,
        pb_index: null,
        stype1: null,
        is_infinite: false,
      },
      {
        index: 1,
        kind: 'node',
        label: 'right',
        chart: 'R2',
        x0: 1,
        y0: 0,
        view_pos: [0.8, 0],
        stability: 'stable',
        weakness_order: null,
        center_reason: null,
        pb_index: null,
        stype1: null,
        is_infinite: false,
      },
    ];
    const [sx, sy] = worldToScreen(0, 0, 400, 400, cam);
    expect(findHoveredSingularity(sx + 4, sy - 3, 400, 400, cam, sings)).toBe(0);
    expect(findHoveredSingularity(sx + 50, sy + 50, 400, 400, cam, sings)).toBeNull();

    const arc = vi.fn();
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arc,
      stroke: vi.fn(),
      fill: vi.fn(),
      closePath: vi.fn(),
      setLineDash: vi.fn(),
      fillText: vi.fn(),
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      lineJoin: 'round',
      lineCap: 'round',
      globalAlpha: 1,
      font: '',
    } as unknown as CanvasRenderingContext2D;
    renderScene(ctx, 400, 400, cam, {
      study: {
        singularities: sings,
        gcf_curves: [],
        separating_curves: [],
        fin_log: '',
        inf_log: '',
        used_numeric_constants: false,
        sing_inf: false,
        p: 1,
        q: 1,
      },
      orbits: [],
      separatrices: [],
      arbitraryCurves: [],
      isoclines: [],
      limitCycles: [],
      view,
      palette: defaultPalette(),
      highlightedSingularityIndex: 0,
    });
    expect(arc).toHaveBeenCalledTimes(3); // disc + 2 highlight halo rings
  });

  it('batches direction-field and flow-arrow draw calls', () => {
    const view = defaultProject().view;
    const cam = defaultCamera(400, 400, view);
    const stroke = vi.fn();
    const fill = vi.fn();
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arc: vi.fn(),
      stroke,
      fill,
      closePath: vi.fn(),
      setLineDash: vi.fn(),
      fillText: vi.fn(),
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      lineJoin: 'round',
      lineCap: 'round',
      globalAlpha: 1,
      font: '',
    } as unknown as CanvasRenderingContext2D;

    const arrows = Array.from({ length: 100 }, (_, i) => ({
      pos: [((i % 10) - 4.5) * 0.15, (Math.floor(i / 10) - 4.5) * 0.15] as [number, number],
      dir: [1, 0] as [number, number],
    }));
    const pts: [number, number][] = Array.from({ length: 40 }, (_, i) => [-0.8 + i * 0.04, 0]);

    renderScene(ctx, 400, 400, cam, {
      study: null,
      orbits: [{ segments: [{ points: pts, stable: null, label: null, flow_dir: 1 }], crossings: [], stop_reason: 'max_points' }],
      separatrices: [],
      arbitraryCurves: [],
      isoclines: [],
      limitCycles: [],
      directionField: arrows,
      showFlowArrows: true,
      view,
      palette: defaultPalette(),
    });

    // Axes (1) + disc border (1) + batched quiver shafts (1) + orbit polyline (1) = 4 strokes
    expect(stroke).toHaveBeenCalledTimes(4);
    // Batched quiver heads (1) + batched flow arrows for the orbit (1) = 2 fills
    expect(fill).toHaveBeenCalledTimes(2);
  });

  it('batches multiple orbits and separatrices into one stroke and fill per style group', () => {
    const view = defaultProject().view;
    const cam = defaultCamera(400, 400, view);
    const stroke = vi.fn();
    const fill = vi.fn();
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arc: vi.fn(),
      stroke,
      fill,
      closePath: vi.fn(),
      setLineDash: vi.fn(),
      fillText: vi.fn(),
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      lineJoin: 'round',
      lineCap: 'round',
      globalAlpha: 1,
      font: '',
    } as unknown as CanvasRenderingContext2D;

    const makeSeg = (y: number, stable: boolean | null) => ({
      points: Array.from({ length: 10 }, (_, i) => [-0.8 + i * 0.15, y] as [number, number]),
      stable,
      label: null,
      flow_dir: 1,
    });

    const orbits = Array.from({ length: 5 }, (_, i) => ({
      segments: [makeSeg(-0.5 + i * 0.1, null), makeSeg(0.1 + i * 0.1, null)],
      crossings: [],
      stop_reason: 'max_points',
    }));
    const separatrices = [
      {
        segments: [makeSeg(-0.4, true), makeSeg(-0.2, true), makeSeg(0.2, false), makeSeg(0.4, false)],
        crossings: [],
        stop_reason: 'max_points',
      },
    ];

    renderScene(ctx, 400, 400, cam, {
      study: null,
      orbits,
      separatrices,
      arbitraryCurves: [],
      isoclines: [],
      limitCycles: [],
      showFlowArrows: true,
      view,
      palette: defaultPalette(),
    });

    // Axes (1) + disc border (1) + orbits (1) + stable seps (1) + unstable seps (1) = 5 strokes
    expect(stroke).toHaveBeenCalledTimes(5);
    // Orbits arrows (1) + stable seps arrows (1) + unstable seps arrows (1) = 3 fills
    expect(fill).toHaveBeenCalledTimes(3);
  });

  it('decimates sub-pixel intermediate vertices while preserving sub-path endpoints across NaN breaks', () => {
    const view = defaultProject().view;
    const cam = defaultCamera(400, 400, view);
    const moveTo = vi.fn();
    const lineTo = vi.fn();
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo,
      lineTo,
      arc: vi.fn(),
      stroke: vi.fn(),
      fill: vi.fn(),
      closePath: vi.fn(),
      setLineDash: vi.fn(),
      fillText: vi.fn(),
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      lineJoin: 'round',
      lineCap: 'round',
      globalAlpha: 1,
      font: '',
    } as unknown as CanvasRenderingContext2D;

    // scale = 172 px/unit, so 0.001 units = 0.172 px (< 0.75 px threshold)
    const densePts: [number, number][] = [
      [0, 0],
      [0.001, 0],
      [0.002, 0],
      [0.003, 0],
      [Number.NaN, Number.NaN],
      [0.5, 0],
      [0.501, 0],
      [0.502, 0],
      [0.6, 0],
      [0.601, 0],
    ];

    renderScene(ctx, 400, 400, cam, {
      study: null,
      orbits: [],
      separatrices: [],
      arbitraryCurves: [{ points: densePts, stable: null, label: null }],
      isoclines: [],
      limitCycles: [],
      showFlowArrows: false,
      view,
      palette: defaultPalette(),
    });

    const curveStart = worldToScreen(0, 0, 400, 400, cam);
    const curveEnd = worldToScreen(0.003, 0, 400, 400, cam);
    const seg2Start = worldToScreen(0.5, 0, 400, 400, cam);
    const seg2Mid = worldToScreen(0.6, 0, 400, 400, cam);
    const seg2End = worldToScreen(0.601, 0, 400, 400, cam);

    // Filter out the 2 axis moveTo/lineTo calls from drawFrame
    const curveMoves = moveTo.mock.calls.slice(2);
    const curveLines = lineTo.mock.calls.slice(2);

    expect(curveMoves).toHaveLength(2);
    expect(curveLines).toHaveLength(3);
    expect(curveMoves[0][0]).toBeCloseTo(curveStart[0], 6);
    expect(curveMoves[0][1]).toBeCloseTo(curveStart[1], 6);
    expect(curveLines[0][0]).toBeCloseTo(curveEnd[0], 6);
    expect(curveLines[0][1]).toBeCloseTo(curveEnd[1], 6);
    expect(curveMoves[1][0]).toBeCloseTo(seg2Start[0], 6);
    expect(curveMoves[1][1]).toBeCloseTo(seg2Start[1], 6);
    expect(curveLines[1][0]).toBeCloseTo(seg2Mid[0], 6);
    expect(curveLines[1][1]).toBeCloseTo(seg2Mid[1], 6);
    expect(curveLines[2][0]).toBeCloseTo(seg2End[0], 6);
    expect(curveLines[2][1]).toBeCloseTo(seg2End[1], 6);
  });

  it('clips segments and caps flow arrows per subpath under deep zoom and huge coords', () => {
    const fill = vi.fn();
    const closePath = vi.fn();
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arc: vi.fn(),
      stroke: vi.fn(),
      fill,
      closePath,
      setLineDash: vi.fn(),
      fillText: vi.fn(),
      fillStyle: '',
      strokeStyle: '',
      lineWidth: 1,
      lineJoin: 'round',
      lineCap: 'round',
      globalAlpha: 1,
      font: '',
    } as unknown as CanvasRenderingContext2D;

    const view = { ...defaultProject().view, kind: 'plane' as const };
    const cam = { cx: 0, cy: 0, scale: 1e6 };
    renderScene(ctx, 800, 600, cam, {
      study: null,
      orbits: [
        {
          segments: [
            {
              points: [
                [0, 0],
                [1e9, 0],
                [1e9, 1e9],
              ],
              stable: null,
              label: null,
              flow_dir: 1,
            },
          ],
          crossings: [],
          stop_reason: 'hit_infinity',
        },
      ],
      separatrices: [],
      arbitraryCurves: [],
      isoclines: [],
      limitCycles: [],
      showFlowArrows: true,
      view,
      palette: defaultPalette(),
    });

    // At most 64 arrowhead triangles emitted (1 batched fill call, <= 64 closePath calls).
    expect(fill).toHaveBeenCalledTimes(1);
    expect(closePath.mock.calls.length).toBeGreaterThan(0);
    expect(closePath.mock.calls.length).toBeLessThanOrEqual(64);
  });

  it('colors semi-elementary subtypes, undetermined weak focus, and center/selected separatrices', () => {
    const pal = defaultPalette();
    const base: SingularityDto = {
      index: 0,
      kind: 'semi_elementary',
      label: 'se',
      chart: 'R2',
      x0: 0,
      y0: 0,
      view_pos: [0, 0],
      stability: null,
      weakness_order: null,
      center_reason: null,
      pb_index: null,
      stype1: 1,
      is_infinite: false,
    };
    expect(singularityColor({ ...base, stype1: 1 }, pal)).toBe(pal.semi_elementary);
    expect(singularityColor({ ...base, stype1: 4 }, pal)).toBe(pal.semi_elementary);
    expect(singularityColor({ ...base, stype1: 5 }, pal)).toBe(pal.node_unstable);
    expect(singularityColor({ ...base, stype1: 6 }, pal)).toBe(pal.saddle);
    expect(singularityColor({ ...base, stype1: 7 }, pal)).toBe(pal.saddle);
    expect(singularityColor({ ...base, stype1: 8 }, pal)).toBe(pal.node_stable);

    expect(singularityColor({ ...base, kind: 'weak_focus', stability: null }, pal)).toBe(
      pal.weak_focus_unknown,
    );
    expect(singularityColor({ ...base, kind: 'weak_focus', stability: 'stable' }, pal)).toBe(
      pal.focus_stable,
    );
    expect(singularityColor({ ...base, kind: 'weak_focus', stability: 'unstable' }, pal)).toBe(
      pal.focus_unstable,
    );

    expect(
      separatrixColor({ points: [], stable: true, label: null, sep_kind: 'center_stable' }, pal),
    ).toBe(pal.sep_center_stable);
    expect(
      separatrixColor({ points: [], stable: false, label: null, sep_kind: 'center_unstable' }, pal),
    ).toBe(pal.sep_center_unstable);
    expect(
      separatrixColor({ points: [], stable: true, label: null, sep_kind: 'stable' }, pal),
    ).toBe(pal.sep_stable);
    expect(
      separatrixColor({ points: [], stable: false, label: null, sep_kind: 'unstable' }, pal),
    ).toBe(pal.sep_unstable);
    expect(separatrixColor({ points: [], stable: false, label: null }, pal)).toBe(pal.sep_unstable);

    const strokes: string[] = [];
    let currentStroke = '';
    const ctx = {
      save: vi.fn(),
      restore: vi.fn(),
      fillRect: vi.fn(),
      beginPath: vi.fn(),
      moveTo: vi.fn(),
      lineTo: vi.fn(),
      arc: vi.fn(),
      stroke: vi.fn(() => {
        strokes.push(currentStroke);
      }),
      fill: vi.fn(),
      closePath: vi.fn(),
      setLineDash: vi.fn(),
      fillText: vi.fn(),
      fillStyle: '',
      get strokeStyle() {
        return currentStroke;
      },
      set strokeStyle(v: string) {
        currentStroke = v;
      },
      lineWidth: 1,
      lineJoin: 'round',
      lineCap: 'round',
      globalAlpha: 1,
      font: '',
    } as unknown as CanvasRenderingContext2D;

    const view = defaultProject().view;
    const cam = defaultCamera(400, 400, view);
    renderScene(ctx, 400, 400, cam, {
      study: {
        singularities: [],
        gcf_curves: [],
        separating_curves: [],
        fin_log: '',
        inf_log: '',
        used_numeric_constants: false,
        sing_inf: true,
        p: 1,
        q: 2,
      },
      orbits: [],
      separatrices: [
        {
          segments: [
            {
              points: [
                [0, 0],
                [0.5, 0],
              ],
              stable: true,
              label: null,
              sep_kind: 'center_stable',
            },
          ],
          crossings: [],
          stop_reason: 'max_points',
        },
        {
          segments: [
            {
              points: [
                [0, 0.2],
                [0.5, 0.2],
              ],
              stable: false,
              label: null,
              sep_kind: 'unstable',
            },
          ],
          crossings: [],
          stop_reason: 'max_points',
        },
      ],
      selectedSeparatrixIndex: 1,
      arbitraryCurves: [],
      isoclines: [],
      limitCycles: [],
      view,
      palette: pal,
      showFlowArrows: false,
    });
    // axes (foreground), outer circle (degenerate_inf), PL inner annulus (foreground), center_stable, selected_sep
    expect(strokes).toContain(pal.degenerate_inf);
    expect(strokes).toContain(pal.sep_center_stable);
    expect(strokes).toContain(pal.selected_sep);
    const degIdx = strokes.indexOf(pal.degenerate_inf!);
    expect(strokes[degIdx + 1]).toBe(pal.foreground);
  });
});
