import init, {
  Session,
  builtin_examples,
  export_pdf,
  export_png,
  export_svg,
  export_tikz,
  import_inp,
  parse_project,
  version,
} from './wasm/pkg/p4_wasm.js';
import type { WorkerRequest, WorkerResponse } from './types';

let ready: Promise<void> | null = null;
let session: Session | null = null;

function ensureInit(): Promise<void> {
  if (!ready) {
    ready = init().then(() => undefined);
  }
  return ready;
}

function reply(msg: WorkerResponse): void {
  self.postMessage(msg);
}

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const req = event.data;
  try {
    await ensureInit();
    switch (req.op) {
      case 'version': {
        reply({ type: 'result', id: req.id, data: version() });
        break;
      }
      case 'builtin_examples': {
        reply({ type: 'result', id: req.id, data: JSON.parse(builtin_examples()) });
        break;
      }
      case 'parse_project': {
        reply({ type: 'result', id: req.id, data: JSON.parse(parse_project(req.json)) });
        break;
      }
      case 'import_inp': {
        reply({ type: 'result', id: req.id, data: JSON.parse(import_inp(req.text)) });
        break;
      }
      case 'study': {
        const nextSession = new Session(JSON.stringify(req.project));
        try {
          const resJson = nextSession.study((fraction: number, message: string) => {
            reply({ type: 'progress', id: req.id, fraction, message });
            return true;
          });
          if (session) {
            session.free();
          }
          session = nextSession;
          reply({ type: 'result', id: req.id, data: JSON.parse(resJson) });
        } catch (err) {
          nextSession.free();
          throw err;
        }
        break;
      }
      case 'integrate_orbit': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.integrate_orbit(req.x, req.y, req.dir, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'continue_last_orbit': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.continue_last_orbit(req.dir, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'plot_all_separatrices': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.plot_all_separatrices(viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'auto_portrait': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.auto_portrait(req.density, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'plot_singularity_separatrices': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.plot_singularity_separatrices(req.singIndex, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'list_singularity_branches': {
        if (!session) throw new Error('Run a study first.');
        const json = session.list_singularity_branches(req.singIndex);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'plot_single_separatrix': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const eps = req.epsilonOverride ?? undefined;
        const json = session.plot_single_separatrix(req.singIndex, req.branchIndex, eps, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'continue_separatrix_branch': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.continue_separatrix_branch(req.singIndex, req.branchIndex, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'remove_separatrix_branch': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.remove_separatrix_branch(req.singIndex, req.branchIndex, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'compute_arbitrary_curve': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const [xMin, xMax, yMin, yMax] = req.bounds;
        const json = session.compute_arbitrary_curve(req.expr, xMin, xMax, yMin, yMax, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'compute_isoclines': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const [xMin, xMax, yMin, yMax] = req.bounds;
        const json = session.compute_isoclines(
          req.vfIndex,
          req.slope ?? undefined,
          xMin,
          xMax,
          yMin,
          yMax,
          viewJson,
        );
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'find_limit_cycles': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = req.sectionSpace
          ? session.find_limit_cycles_in_space(
              req.p0[0],
              req.p0[1],
              req.p1[0],
              req.p1[1],
              req.sectionSpace,
              req.gridSamples,
              viewJson,
            )
          : session.find_limit_cycles(
              req.p0[0],
              req.p0[1],
              req.p1[0],
              req.p1[1],
              req.gridSamples,
              viewJson,
            );
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'inspect_limit_cycles': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.inspect_limit_cycles(
          req.p0[0],
          req.p0[1],
          req.p1[0],
          req.p1[1],
          req.sectionSpace,
          req.gridSamples,
          viewJson,
        );
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'compute_direction_field': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const json = session.compute_direction_field(req.density, viewJson);
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'find_nearest_singularity': {
        if (!session) throw new Error('Run a study first.');
        const viewJson = req.view ? JSON.stringify(req.view) : undefined;
        const idx = session.find_nearest_singularity(req.u, req.v, viewJson);
        reply({ type: 'result', id: req.id, data: idx ?? null });
        break;
      }
      case 'project_scene': {
        if (!session) throw new Error('Run a study first.');
        const json = session.project_scene(JSON.stringify(req.view));
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'project_full_scene': {
        if (!session) throw new Error('Run a study first.');
        const json = session.project_full_scene(JSON.stringify(req.view));
        reply({ type: 'result', id: req.id, data: JSON.parse(json) });
        break;
      }
      case 'set_integration': {
        if (!session) throw new Error('Run a study first.');
        session.set_integration(JSON.stringify(req.integration));
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'undo_orbit': {
        session?.undo_orbit();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'clear_orbits': {
        session?.clear_orbits();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'clear_separatrices': {
        session?.clear_separatrices();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'undo_arbitrary_curve': {
        session?.undo_arbitrary_curve();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'clear_arbitrary_curves': {
        session?.clear_arbitrary_curves();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'undo_isocline': {
        session?.undo_isocline();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'clear_isoclines': {
        session?.clear_isoclines();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'undo_limit_cycle': {
        session?.undo_limit_cycle();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'clear_limit_cycles': {
        session?.clear_limit_cycles();
        reply({ type: 'result', id: req.id, data: null });
        break;
      }
      case 'export_svg': {
        const svg = export_svg(JSON.stringify(req.scene), JSON.stringify(req.options));
        reply({ type: 'result', id: req.id, data: svg });
        break;
      }
      case 'export_pdf': {
        const bytes = export_pdf(JSON.stringify(req.scene), JSON.stringify(req.options));
        reply({ type: 'result', id: req.id, data: bytes });
        break;
      }
      case 'export_tikz': {
        const tex = export_tikz(JSON.stringify(req.scene), JSON.stringify(req.options));
        reply({ type: 'result', id: req.id, data: tex });
        break;
      }
      case 'export_png': {
        const bytes = export_png(JSON.stringify(req.scene), JSON.stringify(req.options));
        reply({ type: 'result', id: req.id, data: bytes });
        break;
      }
    }
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    reply({ type: 'error', id: req.id, error: message });
  }
};
