export type StudyMode = 'all' | 'finite_only' | 'infinite_only' | 'one_point';
export type ViewKind = 'disc' | 'plane' | 'u1' | 'u2' | 'v1' | 'v2';

export interface ParamSpec {
  label: string;
  value: string;
}

export interface VectorFieldSpec {
  xdot: string;
  ydot: string;
  gcf: string;
  params: ParamSpec[];
}

export interface SeparatingCurveSpec {
  expr: string;
  num_points: number;
}

export interface RegionAssignment {
  index: number;
  signs: number[];
}

export interface StudySettings {
  mode: StudyMode;
  numeric: boolean;
  precision: number;
  precision0: number;
  epsilon: number;
  test_sep: boolean;
  taylor_level: number;
  numeric_level: number;
  max_level: number;
  weakness_level: number;
  p: number;
  q: number;
  x0: number;
  y0: number;
  x_min: number;
  x_max: number;
  y_min: number;
  y_max: number;
}

export interface IntegrationSettings {
  h_min: number;
  h_max: number;
  step_size: number;
  tolerance: number;
  max_points: number;
  branch_h_min: number;
  use_original_vf: boolean;
}

export interface ViewSettings {
  kind: ViewKind;
  projection: number;
  x_min: number;
  x_max: number;
  y_min: number;
  y_max: number;
}

export interface ColorPalette {
  background: string;
  foreground: string;
  orbit: string;
  sep_stable: string;
  sep_unstable: string;
  sep_center_stable: string;
  sep_center_unstable: string;
  selected_sep?: string;
  gcf: string;
  degenerate_inf?: string;
  separating_curve: string;
  arbitrary_curve: string;
  isocline: string;
  limit_cycle_stable: string;
  limit_cycle_unstable: string;
  saddle: string;
  node_stable: string;
  node_unstable: string;
  focus_stable: string;
  focus_unstable: string;
  weak_focus_unknown?: string;
  center: string;
  semi_elementary: string;
  non_elementary: string;
  filippov_sliding?: string;
  filippov_escaping?: string;
  pseudo_equilibrium?: string;
  fold_point?: string;
}

export interface Project {
  format_version: number;
  name: string;
  vector_fields: VectorFieldSpec[];
  separating_curves: SeparatingCurveSpec[];
  vf_regions: RegionAssignment[];
  curve_regions: RegionAssignment[];
  study: StudySettings;
  integration: IntegrationSettings;
  view: ViewSettings;
  colors: ColorPalette;
}

export interface SingularityDto {
  index: number;
  kind:
    | 'saddle'
    | 'node'
    | 'strong_focus'
    | 'weak_focus'
    | 'center'
    | 'semi_elementary'
    | 'non_elementary'
    | 'pseudo_equilibrium'
    | 'fold_point'
    | string;
  label: string;
  chart: string;
  x0: number;
  y0: number;
  view_pos: [number, number] | null;
  stability: string | null;
  weakness_order: number | null;
  center_reason: string | null;
  pb_index: number | null;
  stype1: number | null;
  is_infinite: boolean;
  is_virtual?: boolean;
  poincare_index?: number;
  sectors?: string[] | null;
  extended_details?: string | null;
}

export interface PolylineDto {
  points: [number, number][];
  stable: boolean | null;
  label: string | null;
  filippov_mode?: string | null;
  sep_kind?: 'stable' | 'unstable' | 'center_stable' | 'center_unstable' | string | null;
  flow_dir?: number;
}

export interface DirectionArrowDto {
  pos: [number, number];
  dir: [number, number];
}

export interface CrossingDto {
  curve_index: number;
  point: [number, number];
  from_region: number;
  to_region: number;
  mode: string;
}

export interface OrbitDto {
  segments: PolylineDto[];
  crossings: CrossingDto[];
  stop_reason: string;
  sing_index?: number | null;
  branch_index?: number | null;
}

export interface SeparatrixBranchInfo {
  sing_index: number;
  branch_index: number;
  kind: 'stable' | 'unstable' | 'center_stable' | 'center_unstable' | string;
  source: 'hyperbolic' | 'center' | 'blowup' | string;
  chart: string;
  default_epsilon: number;
  active_epsilon: number;
  plotted: boolean;
  stop_reason: string | null;
  point_count: number;
}

export interface SeparatrixUpdateDto {
  separatrices: OrbitDto[];
  connections: SaddleConnectionDto[];
  branches: SeparatrixBranchInfo[];
}

export interface LimitCycleDto {
  section_param: number;
  seed_r2: [number, number];
  seed_view?: [number, number] | null;
  period?: number;
  floquet_multiplier: number;
  stability: string;
  orbit: OrbitDto;
}

export interface ReturnMapSampleDto {
  s: number;
  return_s: number | null;
  displacement: number | null;
  period: number | null;
}

export interface LimitCycleSearchDto {
  cycles: LimitCycleDto[];
  p0: [number, number];
  p1: [number, number];
  section_space: string;
  forward_samples: ReturnMapSampleDto[];
  backward_samples: ReturnMapSampleDto[];
}

export interface PoincareHopfDto {
  applicable: boolean;
  finite_sum: number;
  infinite_sum: number;
  sphere_sum: number;
  expected: number;
  valid: boolean;
  note: string;
}

export interface BendixsonDulacDto {
  divergence_expr: string;
  sign: string;
  no_limit_cycles: boolean;
  summary: string;
}

export interface StudyResult {
  singularities: SingularityDto[];
  gcf_curves: PolylineDto[];
  separating_curves: PolylineDto[];
  fin_log: string;
  inf_log: string;
  fin_log_extended?: string;
  inf_log_extended?: string;
  used_numeric_constants: boolean;
  sing_inf: boolean;
  p: number;
  q: number;
  poincare_hopf?: PoincareHopfDto | null;
  hamiltonian?: string | null;
  bendixson_dulac?: BendixsonDulacDto | null;
}

export interface SaddleConnectionDto {
  kind: 'homoclinic' | 'heteroclinic' | string;
  from_sing: number;
  to_sing: number;
  min_distance: number;
  alignment: number;
  view_pos: [number, number] | null;
}

export interface AutoPortraitDto {
  orbits: OrbitDto[];
  separatrices: OrbitDto[];
  connections: SaddleConnectionDto[];
}

export interface SceneSnapshot {
  study: StudyResult;
  orbits: OrbitDto[];
  separatrices: OrbitDto[];
  limit_cycles: LimitCycleDto[];
  arbitrary_curves: PolylineDto[];
  isoclines: PolylineDto[];
  connections?: SaddleConnectionDto[];
}

export interface ExportCameraDto {
  cx: number;
  cy: number;
  scale: number;
}

export interface ExportSceneDto {
  study: StudyResult | null;
  orbits: OrbitDto[];
  separatrices: OrbitDto[];
  arbitrary_curves: PolylineDto[];
  isoclines: PolylineDto[];
  limit_cycles: LimitCycleDto[];
  direction_field: DirectionArrowDto[];
  connections: SaddleConnectionDto[];
  view: ViewSettings;
  palette: ColorPalette;
}

export interface ExportOptionsDto {
  width: number;
  height: number;
  include_legend?: boolean;
  include_axes?: boolean;
  include_frame?: boolean;
  show_flow_arrows?: boolean;
  line_scale?: number;
  png_scale?: number;
  camera?: ExportCameraDto | null;
  title?: string | null;
}

export function defaultPalette(): ColorPalette {
  return {
    background: '#ffffff',
    foreground: '#0f172a',
    orbit: '#15803d',
    sep_stable: '#1d4ed8',
    sep_unstable: '#dc2626',
    sep_center_stable: '#0891b2',
    sep_center_unstable: '#d97706',
    selected_sep: '#ca8a04',
    gcf: '#059669',
    degenerate_inf: '#059669',
    separating_curve: '#0f766e',
    arbitrary_curve: '#0e7490',
    isocline: '#ec4899',
    limit_cycle_stable: '#a21caf',
    limit_cycle_unstable: '#9f1239',
    saddle: '#16a34a',
    node_stable: '#1d4ed8',
    node_unstable: '#dc2626',
    focus_stable: '#0284c7',
    focus_unstable: '#ea580c',
    weak_focus_unknown: '#0f172a',
    center: '#16a34a',
    semi_elementary: '#c026d3',
    non_elementary: '#0f172a',
    filippov_sliding: '#d97706',
    filippov_escaping: '#be185d',
    pseudo_equilibrium: '#059669',
    fold_point: '#ea580c',
  };
}

export function defaultProject(): Project {
  return {
    format_version: 1,
    name: 'Linear Saddle',
    vector_fields: [{ xdot: 'x', ydot: '-y', gcf: '0', params: [] }],
    separating_curves: [],
    vf_regions: [],
    curve_regions: [],
    study: {
      mode: 'all',
      numeric: true,
      precision: 8,
      precision0: 0,
      epsilon: 0.01,
      test_sep: true,
      taylor_level: 10,
      numeric_level: 10,
      max_level: 10,
      weakness_level: 5,
      p: 1,
      q: 1,
      x0: 0,
      y0: 0,
      x_min: -5,
      x_max: 5,
      y_min: -5,
      y_max: 5,
    },
    integration: {
      h_min: 1e-6,
      h_max: 0.1,
      step_size: 0.01,
      tolerance: 1e-8,
      max_points: 2000,
      branch_h_min: 1e-3,
      use_original_vf: true,
    },
    view: {
      kind: 'disc',
      projection: -1,
      x_min: -5,
      x_max: 5,
      y_min: -5,
      y_max: 5,
    },
    colors: defaultPalette(),
  };
}

export type WorkerRequest =
  | { id: number; op: 'version' }
  | { id: number; op: 'builtin_examples' }
  | { id: number; op: 'parse_project'; json: string }
  | { id: number; op: 'import_inp'; text: string }
  | { id: number; op: 'study'; project: Project }
  | { id: number; op: 'integrate_orbit'; x: number; y: number; dir: number; view?: ViewSettings }
  | { id: number; op: 'continue_last_orbit'; dir?: number; view?: ViewSettings }
  | { id: number; op: 'plot_all_separatrices'; view?: ViewSettings }
  | { id: number; op: 'auto_portrait'; density?: number; view?: ViewSettings }
  | { id: number; op: 'plot_singularity_separatrices'; singIndex: number; view?: ViewSettings }
  | { id: number; op: 'list_singularity_branches'; singIndex: number }
  | {
      id: number;
      op: 'plot_single_separatrix';
      singIndex: number;
      branchIndex: number;
      epsilonOverride?: number | null;
      view?: ViewSettings;
    }
  | {
      id: number;
      op: 'continue_separatrix_branch';
      singIndex: number;
      branchIndex: number;
      view?: ViewSettings;
    }
  | {
      id: number;
      op: 'remove_separatrix_branch';
      singIndex: number;
      branchIndex: number;
      view?: ViewSettings;
    }
  | {
      id: number;
      op: 'compute_arbitrary_curve';
      expr: string;
      bounds: [number, number, number, number];
      view?: ViewSettings;
    }
  | {
      id: number;
      op: 'compute_isoclines';
      vfIndex: number;
      slope: number | null;
      bounds: [number, number, number, number];
      view?: ViewSettings;
    }
  | {
      id: number;
      op: 'find_limit_cycles';
      p0: [number, number];
      p1: [number, number];
      gridSamples: number;
      sectionSpace?: string;
      view?: ViewSettings;
    }
  | {
      id: number;
      op: 'inspect_limit_cycles';
      p0: [number, number];
      p1: [number, number];
      gridSamples: number;
      sectionSpace: string;
      view?: ViewSettings;
    }
  | { id: number; op: 'compute_direction_field'; density: number; view?: ViewSettings }
  | { id: number; op: 'find_nearest_singularity'; u: number; v: number; view?: ViewSettings }
  | { id: number; op: 'project_scene'; view: ViewSettings }
  | { id: number; op: 'project_full_scene'; view: ViewSettings }
  | { id: number; op: 'set_integration'; integration: IntegrationSettings }
  | { id: number; op: 'undo_orbit' }
  | { id: number; op: 'clear_orbits' }
  | { id: number; op: 'clear_separatrices' }
  | { id: number; op: 'undo_arbitrary_curve' }
  | { id: number; op: 'clear_arbitrary_curves' }
  | { id: number; op: 'undo_isocline' }
  | { id: number; op: 'clear_isoclines' }
  | { id: number; op: 'undo_limit_cycle' }
  | { id: number; op: 'clear_limit_cycles' }
  | { id: number; op: 'export_svg'; scene: ExportSceneDto; options: ExportOptionsDto }
  | { id: number; op: 'export_pdf'; scene: ExportSceneDto; options: ExportOptionsDto }
  | { id: number; op: 'export_tikz'; scene: ExportSceneDto; options: ExportOptionsDto }
  | { id: number; op: 'export_png'; scene: ExportSceneDto; options: ExportOptionsDto };

export type WorkerResponse =
  | { type: 'progress'; id: number; fraction: number; message: string }
  | { type: 'result'; id: number; data: unknown }
  | { type: 'error'; id: number; error: string };
