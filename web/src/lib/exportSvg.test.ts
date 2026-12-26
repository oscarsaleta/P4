import { describe, expect, it, vi } from 'vitest';
import { sceneToSvg, triggerDownload } from './exportSvg';
import { defaultCamera, type SceneData } from './renderer';
import { defaultProject } from './types';

function makeSampleScene(): SceneData {
  const proj = defaultProject();
  return {
    study: {
      singularities: [
        {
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
        },
        {
          index: 1,
          kind: 'center',
          label: 'center',
          chart: 'R2',
          x0: 0.2,
          y0: 0.2,
          view_pos: [0.2, 0.2],
          stability: null,
          weakness_order: null,
          center_reason: 'hamiltonian',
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
    orbits: [
      {
        segments: [
          {
            points: [
              [0.1, 0.1],
              [0.2, 0.3],
              [0.4, 0.2],
            ],
            stable: null,
            label: null,
          },
        ],
        crossings: [],
        stop_reason: 'max_points',
      },
    ],
    separatrices: [],
    arbitraryCurves: [],
    isoclines: [],
    limitCycles: [],
    view: proj.view,
    palette: proj.colors,
  };
}

describe('sceneToSvg', () => {
  it('emits valid SVG with viewBox, background, disc, orbit path, and singularity shapes', () => {
    const scene = makeSampleScene();
    const cam = defaultCamera(500, 400, scene.view);
    const svg = sceneToSvg(scene, 500, 400, cam, false);
    expect(svg).toContain('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 500 400"');
    expect(svg).toContain(`fill="${scene.palette.background}"`);
    expect(svg).toContain('<circle');
    expect(svg).toContain('<path d="M');
    expect(svg).toContain(`fill="${scene.palette.saddle}"`);
    expect(svg).toContain(`<polygon points=`);
    expect(svg).not.toContain('Saddle</text>');
  });

  it('expands height and includes legend when includeLegend is true', () => {
    const scene = makeSampleScene();
    const cam = defaultCamera(500, 400, scene.view);
    const svg = sceneToSvg(scene, 500, 400, cam, true);
    expect(svg).toContain('viewBox="0 0 500 438"');
    expect(svg).toContain('Saddle</text>');
    expect(svg).toContain('Orbit</text>');
  });

  it('styles Filippov sliding/escaping curves and pseudo-equilibrium/fold markers', () => {
    const scene = makeSampleScene();
    scene.study!.separating_curves = [
      {
        points: [
          [-0.5, 0],
          [0, 0],
        ],
        stable: null,
        label: null,
        filippov_mode: 'sliding',
      },
      {
        points: [
          [0, 0],
          [0.5, 0],
        ],
        stable: null,
        label: null,
        filippov_mode: 'escaping',
      },
    ];
    scene.study!.singularities.push(
      {
        index: 2,
        kind: 'pseudo_equilibrium',
        label: 'pseudo-eq',
        chart: 'R2',
        x0: -0.25,
        y0: 0,
        view_pos: [-0.25, 0],
        stability: 'stable',
        weakness_order: null,
        center_reason: null,
        pb_index: null,
        stype1: null,
        is_infinite: false,
      },
      {
        index: 3,
        kind: 'fold_point',
        label: 'fold',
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
    );
    const cam = defaultCamera(500, 400, scene.view);
    const svg = sceneToSvg(scene, 500, 400, cam, false);
    expect(svg).toContain(scene.palette.filippov_sliding);
    expect(svg).toContain(scene.palette.filippov_escaping);
    expect(svg).toContain(scene.palette.pseudo_equilibrium);
    expect(svg).toContain(scene.palette.fold_point);
  });

  it('emits direction field arrows and trajectory flow arrowheads in SVG', () => {
    const scene = makeSampleScene();
    scene.directionField = [{ pos: [0.1, 0.1], dir: [1, 0] }];
    scene.orbits[0].segments[0].flow_dir = -1;
    scene.showFlowArrows = true;
    const cam = defaultCamera(500, 400, scene.view);
    const svg = sceneToSvg(scene, 500, 400, cam, false);
    expect(svg).toContain('stroke-opacity="0.36"');
    expect(svg).toContain(`fill="${scene.palette.orbit}"`);
  });

  it('styles degenerate infinity circle, legend entry, and center separatrices', () => {
    const scene = makeSampleScene();
    scene.study!.sing_inf = true;
    scene.palette.degenerate_inf = '#11aa44';
    scene.palette.sep_center_stable = '#22bbcc';
    scene.palette.sep_center_unstable = '#ee7711';
    scene.separatrices = [
      {
        segments: [
          {
            points: [
              [-0.4, 0.1],
              [0.0, 0.1],
            ],
            stable: true,
            label: null,
            sep_kind: 'center_stable',
          },
          {
            points: [
              [0.0, -0.1],
              [0.4, -0.1],
            ],
            stable: false,
            label: null,
            sep_kind: 'center_unstable',
          },
        ],
        crossings: [],
        stop_reason: 'max_points',
      },
    ];
    const cam = defaultCamera(500, 400, scene.view);
    const svg = sceneToSvg(scene, 500, 400, cam, true);
    expect(svg).toContain('stroke="#11aa44" stroke-opacity="1" stroke-width="2.2"');
    expect(svg).toContain('Sing. at ∞');
    expect(svg).toContain('#22bbcc');
    expect(svg).toContain('#ee7711');
  });
});

describe('triggerDownload', () => {
  it('invokes Tauri save_file when __TAURI_INTERNALS__ is present', async () => {
    const invoke = vi.fn().mockResolvedValue(true);
    const originalWindow = (globalThis as { window?: unknown }).window;
    (globalThis as { window?: unknown }).window = {
      __TAURI_INTERNALS__: { invoke },
    };
    try {
      const blob = new Blob(['hi'], { type: 'text/plain' });
      await triggerDownload(blob, 'plot.svg');
      expect(invoke).toHaveBeenCalledTimes(1);
      expect(invoke).toHaveBeenCalledWith('save_file', {
        filename: 'plot.svg',
        bytes: [104, 105],
      });
    } finally {
      if (originalWindow === undefined) {
        delete (globalThis as { window?: unknown }).window;
      } else {
        (globalThis as { window?: unknown }).window = originalWindow;
      }
    }
  });
});
