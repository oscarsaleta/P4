import type {
  AutoPortraitDto,
  DirectionArrowDto,
  ExportOptionsDto,
  ExportSceneDto,
  IntegrationSettings,
  LimitCycleDto,
  LimitCycleSearchDto,
  OrbitDto,
  PolylineDto,
  Project,
  SceneSnapshot,
  SeparatrixBranchInfo,
  SeparatrixUpdateDto,
  StudyResult,
  ViewSettings,
  WorkerRequest,
  WorkerResponse,
} from './types';

export class CancelledError extends Error {
  constructor(message = 'Study cancelled.') {
    super(message);
    this.name = 'CancelledError';
  }
}

interface Pending {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
  onProgress?: (fraction: number, message: string) => void;
}

export class EngineClient {
  private worker: Worker;
  private nextId = 1;
  private pending = new Map<number, Pending>();

  constructor() {
    this.worker = this.spawn();
  }

  private spawn(): Worker {
    const w = new Worker(new URL('./engine.worker.ts', import.meta.url), { type: 'module' });
    w.onmessage = (event: MessageEvent<WorkerResponse>) => {
      const msg = event.data;
      const entry = this.pending.get(msg.id);
      if (!entry) return;
      if (msg.type === 'progress') {
        entry.onProgress?.(msg.fraction, msg.message);
      } else if (msg.type === 'result') {
        this.pending.delete(msg.id);
        entry.resolve(msg.data);
      } else {
        this.pending.delete(msg.id);
        entry.reject(new Error(msg.error));
      }
    };
    w.onerror = (event) => {
      const err = new Error(event.message || 'Web Worker error');
      for (const [, entry] of this.pending) {
        entry.reject(err);
      }
      this.pending.clear();
    };
    return w;
  }

  private call<T>(
    req: DistributiveOmit<WorkerRequest, 'id'>,
    onProgress?: (fraction: number, message: string) => void,
  ): Promise<T> {
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      this.pending.set(id, {
        resolve: resolve as (v: unknown) => void,
        reject,
        onProgress,
      });
      this.worker.postMessage({ ...req, id } as WorkerRequest);
    });
  }

  cancel(): void {
    this.worker.terminate();
    for (const [, entry] of this.pending) {
      entry.reject(new CancelledError());
    }
    this.pending.clear();
    this.worker = this.spawn();
  }

  dispose(): void {
    this.worker.terminate();
    this.pending.clear();
  }

  version(): Promise<string> {
    return this.call({ op: 'version' });
  }

  builtinExamples(): Promise<Project[]> {
    return this.call({ op: 'builtin_examples' });
  }

  parseProject(json: string): Promise<Project> {
    return this.call({ op: 'parse_project', json });
  }

  importInp(text: string): Promise<Project> {
    return this.call({ op: 'import_inp', text });
  }

  study(
    project: Project,
    onProgress?: (fraction: number, message: string) => void,
  ): Promise<StudyResult> {
    return this.call({ op: 'study', project }, onProgress);
  }

  integrateOrbit(x: number, y: number, dir: number, view?: ViewSettings): Promise<OrbitDto> {
    return this.call({ op: 'integrate_orbit', x, y, dir, view });
  }

  continueLastOrbit(dir?: number, view?: ViewSettings): Promise<OrbitDto> {
    return this.call({ op: 'continue_last_orbit', dir, view });
  }

  plotAllSeparatrices(view?: ViewSettings): Promise<OrbitDto[]> {
    return this.call({ op: 'plot_all_separatrices', view });
  }

  autoPortrait(density?: number, view?: ViewSettings): Promise<AutoPortraitDto> {
    return this.call({ op: 'auto_portrait', density, view });
  }

  plotSingularitySeparatrices(singIndex: number, view?: ViewSettings): Promise<OrbitDto[]> {
    return this.call({ op: 'plot_singularity_separatrices', singIndex, view });
  }

  listSingularityBranches(singIndex: number): Promise<SeparatrixBranchInfo[]> {
    return this.call({ op: 'list_singularity_branches', singIndex });
  }

  plotSingleSeparatrix(
    singIndex: number,
    branchIndex: number,
    epsilonOverride?: number | null,
    view?: ViewSettings,
  ): Promise<SeparatrixUpdateDto> {
    return this.call({
      op: 'plot_single_separatrix',
      singIndex,
      branchIndex,
      epsilonOverride,
      view,
    });
  }

  continueSeparatrixBranch(
    singIndex: number,
    branchIndex: number,
    view?: ViewSettings,
  ): Promise<SeparatrixUpdateDto> {
    return this.call({ op: 'continue_separatrix_branch', singIndex, branchIndex, view });
  }

  removeSeparatrixBranch(
    singIndex: number,
    branchIndex: number,
    view?: ViewSettings,
  ): Promise<SeparatrixUpdateDto> {
    return this.call({ op: 'remove_separatrix_branch', singIndex, branchIndex, view });
  }

  computeArbitraryCurve(
    expr: string,
    bounds: [number, number, number, number],
    view?: ViewSettings,
  ): Promise<PolylineDto[]> {
    return this.call({ op: 'compute_arbitrary_curve', expr, bounds, view });
  }

  computeIsoclines(
    vfIndex: number,
    slope: number | null,
    bounds: [number, number, number, number],
    view?: ViewSettings,
  ): Promise<PolylineDto[]> {
    return this.call({ op: 'compute_isoclines', vfIndex, slope, bounds, view });
  }

  findLimitCycles(
    p0: [number, number],
    p1: [number, number],
    gridSamples: number,
    view?: ViewSettings,
    sectionSpace?: string,
  ): Promise<LimitCycleDto[]> {
    return this.call({ op: 'find_limit_cycles', p0, p1, gridSamples, sectionSpace, view });
  }

  inspectLimitCycles(
    p0: [number, number],
    p1: [number, number],
    gridSamples: number,
    sectionSpace: string,
    view?: ViewSettings,
  ): Promise<LimitCycleSearchDto> {
    return this.call({ op: 'inspect_limit_cycles', p0, p1, gridSamples, sectionSpace, view });
  }

  computeDirectionField(density: number, view?: ViewSettings): Promise<DirectionArrowDto[]> {
    return this.call({ op: 'compute_direction_field', density, view });
  }

  findNearestSingularity(u: number, v: number, view?: ViewSettings): Promise<number | null> {
    return this.call({ op: 'find_nearest_singularity', u, v, view });
  }

  projectScene(view: ViewSettings): Promise<StudyResult> {
    return this.call({ op: 'project_scene', view });
  }

  projectFullScene(view: ViewSettings): Promise<SceneSnapshot> {
    return this.call({ op: 'project_full_scene', view });
  }

  setIntegration(integration: IntegrationSettings): Promise<void> {
    return this.call({ op: 'set_integration', integration });
  }

  undoOrbit(): Promise<void> {
    return this.call({ op: 'undo_orbit' });
  }

  clearOrbits(): Promise<void> {
    return this.call({ op: 'clear_orbits' });
  }

  clearSeparatrices(): Promise<void> {
    return this.call({ op: 'clear_separatrices' });
  }

  undoArbitraryCurve(): Promise<void> {
    return this.call({ op: 'undo_arbitrary_curve' });
  }

  clearArbitraryCurves(): Promise<void> {
    return this.call({ op: 'clear_arbitrary_curves' });
  }

  undoIsocline(): Promise<void> {
    return this.call({ op: 'undo_isocline' });
  }

  clearIsoclines(): Promise<void> {
    return this.call({ op: 'clear_isoclines' });
  }

  undoLimitCycle(): Promise<void> {
    return this.call({ op: 'undo_limit_cycle' });
  }

  clearLimitCycles(): Promise<void> {
    return this.call({ op: 'clear_limit_cycles' });
  }

  exportSvg(scene: ExportSceneDto, options: ExportOptionsDto): Promise<string> {
    return this.call({ op: 'export_svg', scene, options });
  }

  exportPdf(scene: ExportSceneDto, options: ExportOptionsDto): Promise<Uint8Array> {
    return this.call({ op: 'export_pdf', scene, options });
  }

  exportTikz(scene: ExportSceneDto, options: ExportOptionsDto): Promise<string> {
    return this.call({ op: 'export_tikz', scene, options });
  }

  exportPng(scene: ExportSceneDto, options: ExportOptionsDto): Promise<Uint8Array> {
    return this.call({ op: 'export_png', scene, options });
  }
}

type DistributiveOmit<T, K extends keyof never> = T extends unknown ? Omit<T, K> : never;
