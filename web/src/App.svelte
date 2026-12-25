<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import HelpAboutDialogs from './components/HelpAboutDialogs.svelte';
  import Legend from './components/Legend.svelte';
  import ParameterSliders from './components/ParameterSliders.svelte';
  import PlotCanvas from './components/PlotCanvas.svelte';
  import ReturnMapPlot from './components/ReturnMapPlot.svelte';
  import ZoomWindow from './components/ZoomWindow.svelte';
  import { CancelledError, EngineClient } from './lib/engineClient';
  import { BUILD_INFO, formatCommitTimestamp, hasBuildInfo } from './lib/buildInfo';
  import { triggerDownload } from './lib/exportSvg';
  import {
    THEME_STORAGE_KEY,
    adaptPaletteForTheme,
    applyThemeToDocument,
    darkPalette,
    isPaletteEqual,
    loadThemePreference,
    paletteForTheme,
    resolveTheme,
    saveThemePreference,
    type ResolvedTheme,
    type ThemePreference,
  } from './lib/theme';
  import {
    defaultPalette,
    defaultProject,
    type ColorPalette,
    type DirectionArrowDto,
    type ExportOptionsDto,
    type ExportSceneDto,
    type LimitCycleDto,
    type LimitCycleSearchDto,
    type OrbitDto,
    type PolylineDto,
    type Project,
    type SaddleConnectionDto,
    type StudyMode,
    type StudyResult,
    type ViewKind,
    type ViewSettings,
  } from './lib/types';

  type ToolMode = 'pan' | 'orbit_fwd' | 'orbit_bwd' | 'orbit_both' | 'pick_sep' | 'pick_lc';

  const STORAGE_KEY = 'p4-web-project-v1';

  const engine = new EngineClient();

  function getSystemDark(): boolean {
    return (
      typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches
    );
  }

  const initialThemePref: ThemePreference = loadThemePreference();
  const initialSystemDark: boolean = getSystemDark();
  const initialTheme: ResolvedTheme = resolveTheme(initialThemePref, initialSystemDark);

  let themePref = $state<ThemePreference>(initialThemePref);
  let systemDark = $state<boolean>(initialSystemDark);
  const resolvedTheme = $derived<ResolvedTheme>(resolveTheme(themePref, systemDark));
  let lastAppliedTheme: ResolvedTheme = initialTheme;

  let project = $state<Project>(loadSavedProject(initialTheme));
  let examples = $state<Project[]>([]);
  let wasmVersion = $state('...');
  const showBuildTooltip = hasBuildInfo(BUILD_INFO);
  const commitTimestampLabel = formatCommitTimestamp(BUILD_INFO.commitTimestamp);
  let versionTooltipDismissed = $state(false);
  let studyResult = $state<StudyResult | null>(null);
  let studyKey = $state(0);
  let overlayKey = $state(0);
  let orbits = $state<OrbitDto[]>([]);
  let separatrices = $state<OrbitDto[]>([]);
  let connections = $state<SaddleConnectionDto[]>([]);
  let arbitraryCurves = $state<PolylineDto[]>([]);
  let arbitraryCurveCount = $state(0);
  let isoclines = $state<PolylineDto[]>([]);
  let isoclineCount = $state(0);
  let limitCycles = $state<LimitCycleDto[]>([]);
  let lastLcSearch = $state<LimitCycleSearchDto | null>(null);
  let showDirectionField = $state(false);
  let dirFieldDensity = $state(16);
  let showFlowArrows = $state(true);
  let directionField = $state<DirectionArrowDto[]>([]);
  let orbitSeeds = $state<{ x: number; y: number; mode: 'fwd' | 'bwd' | 'both' }[]>([]);
  let autoPortraitActive = $state(false);
  let autoSepsActive = $state(false);
  let refreshLimitCyclesOnScrub = $state(false);
  let paramRefreshTimer: ReturnType<typeof setTimeout> | null = null;
  let paramRefreshRunning = $state(false);
  let paramRefreshPending = false;

  let busy = $state(false);
  let progress = $state<number | null>(null);
  let statusMsg = $state('Ready');
  let errorMsg = $state<string | null>(null);
  let sidebarTab = $state<'equations' | 'piecewise' | 'study' | 'tools' | 'view'>('equations');
  let outputTab = $state<'singularities' | 'fin' | 'inf'>('singularities');
  let toolMode = $state<ToolMode>('pan');

  // Plot tool inputs
  let orbitX = $state(1.0);
  let orbitY = $state(0.5);
  let curveExpr = $state('x^2 + y^2 - 1');
  let curveBound = $state(5);
  let isoVfIndex = $state(0);
  let isoSlope = $state('0');
  let lcX0 = $state(0.5);
  let lcY0 = $state(0);
  let lcX1 = $state(3.5);
  let lcY1 = $state(0);
  let lcGrid = $state(24);
  let lcSectionMode = $state<'r2' | 'view'>('r2');
  let lcDraftPoint = $state<[number, number] | null>(null);
  let lcPendingR2 = $state<[number, number] | null>(null);

  // Export & dialogs
  let svgLegend = $state(true);
  let pngScale = $state(2);
  let helpOpen = $state(false);
  let aboutOpen = $state(false);

  // Secondary zoom windows
  let nextZoomId = 1;
  let zoomWindows = $state<{ id: number; view: ViewSettings }[]>([]);

  let fileInputEl: HTMLInputElement | undefined = $state();
  let mainPlot: PlotCanvas | undefined = $state();

  function loadSavedProject(theme: ResolvedTheme): Project {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as Project;
        if (parsed && Array.isArray(parsed.vector_fields) && parsed.vector_fields.length > 0) {
          if (theme === 'dark' && parsed.colors && isPaletteEqual(parsed.colors, defaultPalette())) {
            parsed.colors = darkPalette();
          }
          return parsed;
        }
      }
    } catch {
      // ignore invalid localStorage
    }
    return { ...defaultProject(), colors: paletteForTheme(theme) };
  }

  $effect(() => {
    applyThemeToDocument(themePref);
    saveThemePreference(themePref);
  });

  $effect(() => {
    if (typeof window === 'undefined') return;
    const mq =
      typeof window.matchMedia === 'function'
        ? window.matchMedia('(prefers-color-scheme: dark)')
        : null;
    const onSchemeChange = (e: MediaQueryListEvent) => {
      systemDark = e.matches;
    };
    const onStorage = (e: StorageEvent) => {
      if (e.key === THEME_STORAGE_KEY || e.key === null) {
        themePref = loadThemePreference();
      }
    };
    mq?.addEventListener('change', onSchemeChange);
    window.addEventListener('storage', onStorage);
    return () => {
      mq?.removeEventListener('change', onSchemeChange);
      window.removeEventListener('storage', onStorage);
    };
  });

  $effect(() => {
    const next = resolvedTheme;
    if (next !== lastAppliedTheme) {
      const prev = lastAppliedTheme;
      lastAppliedTheme = next;
      project.colors = adaptPaletteForTheme(
        untrack(() => project.colors),
        prev,
        next,
      );
    }
  });

  $effect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(project));
    } catch {
      // ignore storage quota errors
    }
  });

  onMount(async () => {
    try {
      const [ver, exs] = await Promise.all([engine.version(), engine.builtinExamples()]);
      wasmVersion = ver;
      examples = exs;
      await runStudy();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
      statusMsg = 'Initialization failed';
    }
  });

  onDestroy(() => {
    if (paramRefreshTimer !== null) {
      clearTimeout(paramRefreshTimer);
      paramRefreshTimer = null;
    }
    engine.dispose();
  });

  function clearOverlays(): void {
    orbits = [];
    orbitSeeds = [];
    autoPortraitActive = false;
    autoSepsActive = false;
    separatrices = [];
    connections = [];
    arbitraryCurves = [];
    arbitraryCurveCount = 0;
    isoclines = [];
    isoclineCount = 0;
    limitCycles = [];
    lastLcSearch = null;
    lcDraftPoint = null;
    lcPendingR2 = null;
    overlayKey += 1;
  }

  const integrationError = $derived.by(() => {
    const i = project.integration;
    if (
      !Number.isFinite(i.h_min) ||
      !Number.isFinite(i.h_max) ||
      !Number.isFinite(i.step_size) ||
      !Number.isFinite(i.tolerance) ||
      !Number.isFinite(i.branch_h_min) ||
      !Number.isFinite(i.max_points)
    ) {
      return 'All integration parameters must be finite numbers.';
    }
    if (i.h_min <= 0) return 'h_min must be greater than 0.';
    if (i.h_max <= 0) return 'h_max must be greater than 0.';
    if (i.h_min > i.h_max) return 'h_min must be less than or equal to h_max.';
    if (i.step_size <= 0) return 'step must be greater than 0.';
    if (i.tolerance <= 0) return 'tol must be greater than 0.';
    if (i.branch_h_min <= 0) return 'branch h must be greater than 0.';
    if (i.max_points < 1 || i.max_points > 50000) {
      return 'max pts must be between 1 and 50000.';
    }
    return null;
  });

  async function syncIntegration(): Promise<boolean> {
    if (!studyResult) return false;
    if (integrationError) {
      errorMsg = integrationError;
      return false;
    }
    await engine.setIntegration($state.snapshot(project.integration));
    return true;
  }

  async function runStudy(): Promise<void> {
    if (busy) return;
    busy = true;
    errorMsg = null;
    progress = 0;
    statusMsg = 'Starting study...';
    clearOverlays();
    try {
      const snapshot = $state.snapshot(project) as Project;
      const res = await engine.study(snapshot, (frac, msg) => {
        progress = frac;
        statusMsg = msg;
      });
      studyResult = res;
      studyKey += 1;
      progress = 1;
      statusMsg = `Done — ${res.singularities.length} singularities`;
      if (showDirectionField) {
        const v = $state.snapshot(project.view) as ViewSettings;
        directionField = await engine.computeDirectionField(dirFieldDensity, v);
      } else {
        directionField = [];
      }
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  function cancelStudy(): void {
    engine.cancel();
    busy = false;
    studyResult = null;
    studyKey = 0;
    clearOverlays();
    statusMsg = 'Cancelled';
  }

  function applyThemePaletteToProject(nextProj: Project): Project {
    if (resolvedTheme === 'dark' && isPaletteEqual(nextProj.colors, defaultPalette())) {
      return { ...nextProj, colors: darkPalette() };
    }
    return nextProj;
  }

  async function loadExample(idx: number): Promise<void> {
    if (busy) return;
    const ex = examples[idx];
    if (!ex) return;
    project = applyThemePaletteToProject(structuredClone($state.snapshot(ex)) as Project);
    await runStudy();
  }

  async function integrateAt(x: number, y: number, mode: 'fwd' | 'bwd' | 'both'): Promise<void> {
    if (!studyResult || busy) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = 'Integrating orbit...';
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const added: OrbitDto[] = [];
      if (mode === 'fwd' || mode === 'both') {
        added.push(await engine.integrateOrbit(x, y, 1, view));
      }
      if (mode === 'bwd' || mode === 'both') {
        added.push(await engine.integrateOrbit(x, y, -1, view));
      }
      orbits = [...orbits, ...added];
      orbitSeeds = [...orbitSeeds, { x, y, mode }];
      overlayKey += 1;
      statusMsg = `Added orbit at (${x.toFixed(3)}, ${y.toFixed(3)})`;
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  async function continueOrbit(): Promise<void> {
    if (!studyResult || busy || orbits.length === 0) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = 'Continuing last orbit...';
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const updated = await engine.continueLastOrbit(undefined, view);
      orbits = [...orbits.slice(0, -1), updated];
      overlayKey += 1;
      statusMsg = 'Continued last orbit';
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  async function plotAllSeps(): Promise<void> {
    if (!studyResult || busy) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = 'Integrating separatrices...';
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const seps = await engine.plotAllSeparatrices(view);
      separatrices = seps;
      autoSepsActive = true;
      const snap = await engine.projectFullScene(view);
      connections = snap.connections ?? [];
      overlayKey += 1;
      statusMsg =
        connections.length > 0
          ? `Plotted ${seps.length} separatrix branches — ${connections.length} connection(s) detected`
          : `Plotted ${seps.length} separatrix branches`;
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  async function runAutoPortrait(): Promise<void> {
    if (!studyResult || busy) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = 'Generating Auto Portrait...';
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const res = await engine.autoPortrait(undefined, view);
      separatrices = res.separatrices;
      orbits = res.orbits;
      connections = res.connections;
      autoPortraitActive = true;
      autoSepsActive = true;
      orbitSeeds = [];
      overlayKey += 1;
      statusMsg =
        connections.length > 0
          ? `Auto Portrait: ${res.orbits.length} orbits, ${res.separatrices.length} sep. branches, ${connections.length} connection(s)`
          : `Auto Portrait: ${res.orbits.length} orbits, ${res.separatrices.length} sep. branches`;
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  async function plotCurve(): Promise<void> {
    if (!studyResult || busy) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = `Computing curve ${curveExpr} = 0...`;
    try {
      const b = Math.max(0.5, Math.abs(curveBound));
      const view = $state.snapshot(project.view) as ViewSettings;
      const lines = await engine.computeArbitraryCurve(curveExpr, [-b, b, -b, b], view);
      arbitraryCurves = [...arbitraryCurves, ...lines];
      arbitraryCurveCount += 1;
      overlayKey += 1;
      statusMsg = `Plotted curve ${curveExpr} = 0`;
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  async function undoArbitraryCurve(): Promise<void> {
    if (!studyResult || busy || arbitraryCurveCount === 0) return;
    busy = true;
    progress = null;
    errorMsg = null;
    try {
      await engine.undoArbitraryCurve();
      const view = $state.snapshot(project.view) as ViewSettings;
      const snap = await engine.projectFullScene(view);
      arbitraryCurves = snap.arbitrary_curves;
      arbitraryCurveCount = Math.max(0, arbitraryCurveCount - 1);
      overlayKey += 1;
      statusMsg = 'Removed last curve';
    } catch (err) {
      if (!(err instanceof CancelledError)) {
        errorMsg = err instanceof Error ? err.message : String(err);
      }
    } finally {
      busy = false;
    }
  }

  async function plotIsocline(): Promise<void> {
    if (!studyResult || busy) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = 'Computing isocline...';
    try {
      const b = Math.max(0.5, Math.abs(curveBound));
      const trimmed = isoSlope.trim();
      const slope = trimmed === '' ? null : Number(trimmed);
      if (slope !== null && !Number.isFinite(slope)) {
        throw new Error('Isocline slope must be a finite number or blank for P = 0');
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const lines = await engine.computeIsoclines(isoVfIndex, slope, [-b, b, -b, b], view);
      isoclines = [...isoclines, ...lines];
      isoclineCount += 1;
      overlayKey += 1;
      statusMsg = slope === null ? 'Plotted vertical nullcline P = 0' : `Plotted isocline slope ${slope}`;
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  async function undoIsocline(): Promise<void> {
    if (!studyResult || busy || isoclineCount === 0) return;
    busy = true;
    progress = null;
    errorMsg = null;
    try {
      await engine.undoIsocline();
      const view = $state.snapshot(project.view) as ViewSettings;
      const snap = await engine.projectFullScene(view);
      isoclines = snap.isoclines;
      isoclineCount = Math.max(0, isoclineCount - 1);
      overlayKey += 1;
      statusMsg = 'Removed last isocline';
    } catch (err) {
      if (!(err instanceof CancelledError)) {
        errorMsg = err instanceof Error ? err.message : String(err);
      }
    } finally {
      busy = false;
    }
  }

  function activeSectionSpace(): string {
    if (lcSectionMode === 'r2' || project.view.kind === 'plane') return 'r2';
    return project.view.kind;
  }

  async function searchLimitCycles(): Promise<void> {
    if (!studyResult || busy) return;
    errorMsg = null;
    statusMsg = 'Searching limit cycles...';
    busy = true;
    progress = null;
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const space = activeSectionSpace();
      const result = await engine.inspectLimitCycles(
        [lcX0, lcY0],
        [lcX1, lcY1],
        Math.max(4, Math.round(lcGrid)),
        space,
        view,
      );
      lastLcSearch = result;
      limitCycles = [...limitCycles, ...result.cycles];
      overlayKey += 1;
      statusMsg =
        result.cycles.length > 0
          ? `Found ${result.cycles.length} limit cycle(s)`
          : 'No limit cycles found on segment';
    } catch (err) {
      if (err instanceof CancelledError) {
        statusMsg = 'Cancelled';
      } else {
        errorMsg = err instanceof Error ? err.message : String(err);
        statusMsg = 'Error';
      }
    } finally {
      busy = false;
    }
  }

  async function onCanvasClick(pt: { u: number; v: number; r2: [number, number] | null }): Promise<void> {
    if (!studyResult || busy || toolMode === 'pan') return;
    if (toolMode === 'pick_sep') {
      busy = true;
      progress = null;
      errorMsg = null;
      statusMsg = 'Integrating singularity separatrices...';
      try {
        if (!(await syncIntegration())) {
          statusMsg = 'Invalid integration parameters';
          return;
        }
        const view = $state.snapshot(project.view) as ViewSettings;
        const idx = await engine.findNearestSingularity(pt.u, pt.v, view);
        if (idx === null) {
          statusMsg = 'No singularity near click';
          return;
        }
        const seps = await engine.plotSingularitySeparatrices(idx, view);
        separatrices = [...separatrices, ...seps];
        overlayKey += 1;
        statusMsg = `Plotted ${seps.length} separatrix branch(es) for singularity #${idx}`;
      } catch (err) {
        if (err instanceof CancelledError) {
          statusMsg = 'Cancelled';
        } else {
          errorMsg = err instanceof Error ? err.message : String(err);
          statusMsg = 'Error';
        }
      } finally {
        busy = false;
      }
      return;
    }
    if (toolMode === 'pick_lc') {
      const useViewCoords = lcSectionMode === 'view' && project.view.kind !== 'plane';
      if (!useViewCoords && !pt.r2) {
        statusMsg = 'Click inside the Poincaré disc boundary';
        return;
      }
      const [sx, sy] = useViewCoords ? [pt.u, pt.v] : pt.r2!;
      if (!lcPendingR2) {
        lcPendingR2 = [sx, sy];
        lcDraftPoint = [pt.u, pt.v];
        lcX0 = Number(sx.toFixed(3));
        lcY0 = Number(sy.toFixed(3));
        statusMsg = 'Limit cycle segment start set — click end point';
      } else {
        lcX1 = Number(sx.toFixed(3));
        lcY1 = Number(sy.toFixed(3));
        lcPendingR2 = null;
        lcDraftPoint = null;
        await searchLimitCycles();
      }
      return;
    }
    if (!pt.r2) {
      statusMsg = 'Click inside the Poincaré disc boundary';
      return;
    }
    const [rx, ry] = pt.r2;
    if (toolMode === 'orbit_fwd') {
      orbitX = Number(rx.toFixed(4));
      orbitY = Number(ry.toFixed(4));
      await integrateAt(rx, ry, 'fwd');
    } else if (toolMode === 'orbit_bwd') {
      orbitX = Number(rx.toFixed(4));
      orbitY = Number(ry.toFixed(4));
      await integrateAt(rx, ry, 'bwd');
    } else if (toolMode === 'orbit_both') {
      orbitX = Number(rx.toFixed(4));
      orbitY = Number(ry.toFixed(4));
      await integrateAt(rx, ry, 'both');
    }
  }

  async function refreshAfterParamChange(): Promise<void> {
    if (paramRefreshRunning) {
      paramRefreshPending = true;
      return;
    }
    paramRefreshRunning = true;
    errorMsg = null;
    try {
      const snapshot = $state.snapshot(project) as Project;
      const view = $state.snapshot(project.view) as ViewSettings;
      const res = await engine.study(snapshot);
      studyResult = res;
      studyKey += 1;
      if (autoPortraitActive) {
        const ap = await engine.autoPortrait(undefined, view);
        separatrices = ap.separatrices;
        orbits = ap.orbits;
        connections = ap.connections;
      } else {
        if (autoSepsActive) {
          separatrices = await engine.plotAllSeparatrices(view);
          const snap = await engine.projectFullScene(view);
          connections = snap.connections ?? [];
        } else {
          separatrices = [];
          connections = [];
        }
        const reOrbits: OrbitDto[] = [];
        for (const seed of orbitSeeds.slice(-16)) {
          if (seed.mode === 'fwd' || seed.mode === 'both') {
            reOrbits.push(await engine.integrateOrbit(seed.x, seed.y, 1, view));
          }
          if (seed.mode === 'bwd' || seed.mode === 'both') {
            reOrbits.push(await engine.integrateOrbit(seed.x, seed.y, -1, view));
          }
        }
        orbits = reOrbits;
      }
      if (showDirectionField) {
        directionField = await engine.computeDirectionField(dirFieldDensity, view);
      } else {
        directionField = [];
      }
      if (refreshLimitCyclesOnScrub && lastLcSearch) {
        const lcRes = await engine.inspectLimitCycles(
          lastLcSearch.p0,
          lastLcSearch.p1,
          Math.max(4, Math.round(lcGrid)),
          lastLcSearch.section_space,
          view,
        );
        lastLcSearch = lcRes;
        limitCycles = lcRes.cycles;
      } else {
        limitCycles = [];
      }
      overlayKey += 1;
      statusMsg = `Updated — ${res.singularities.length} singularities`;
    } catch (err) {
      if (!(err instanceof CancelledError)) {
        errorMsg = err instanceof Error ? err.message : String(err);
      }
    } finally {
      paramRefreshRunning = false;
      if (paramRefreshPending) {
        paramRefreshPending = false;
        void refreshAfterParamChange();
      }
    }
  }

  function onParamSliderChange(vfIndex: number, paramIndex: number, nextValue: string): void {
    const vf = project.vector_fields[vfIndex];
    if (!vf || !vf.params[paramIndex]) return;
    vf.params[paramIndex].value = nextValue;
    if (paramRefreshTimer !== null) clearTimeout(paramRefreshTimer);
    paramRefreshTimer = setTimeout(() => {
      paramRefreshTimer = null;
      void refreshAfterParamChange();
    }, 80);
  }

  function addVectorField(): void {
    project.vector_fields.push({ xdot: 'x', ydot: '-y', gcf: '0', params: [] });
  }
  function removeVectorField(i: number): void {
    if (project.vector_fields.length <= 1) return;
    project.vector_fields.splice(i, 1);
  }
  function addParam(vfIdx: number): void {
    project.vector_fields[vfIdx].params.push({ label: 'a', value: '1' });
  }
  function removeParam(vfIdx: number, pIdx: number): void {
    project.vector_fields[vfIdx].params.splice(pIdx, 1);
  }
  function addSeparatingCurve(): void {
    project.separating_curves.push({ expr: 'x', num_points: 400 });
  }
  function removeSeparatingCurve(i: number): void {
    project.separating_curves.splice(i, 1);
  }
  function addRegion(): void {
    const signs = project.separating_curves.map(() => 1);
    project.vf_regions.push({ index: 0, signs });
  }
  function removeRegion(i: number): void {
    project.vf_regions.splice(i, 1);
  }

  function slugName(): string {
    return project.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'p4-plot';
  }

  async function saveJson(): Promise<void> {
    try {
      const blob = new Blob([JSON.stringify(project, null, 2)], { type: 'application/json' });
      await triggerDownload(blob, `${slugName()}.json`);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  function buildExportPayload(): { sceneDto: ExportSceneDto; options: ExportOptionsDto } | null {
    if (!mainPlot) return null;
    const { width, height } = mainPlot.getSize();
    const cam = mainPlot.getCamera();
    const sceneDto: ExportSceneDto = {
      study: $state.snapshot(studyResult) as StudyResult | null,
      orbits: $state.snapshot(orbits) as OrbitDto[],
      separatrices: $state.snapshot(separatrices) as OrbitDto[],
      arbitrary_curves: $state.snapshot(arbitraryCurves) as PolylineDto[],
      isoclines: $state.snapshot(isoclines) as PolylineDto[],
      limit_cycles: $state.snapshot(limitCycles) as LimitCycleDto[],
      direction_field: showDirectionField
        ? ($state.snapshot(directionField) as DirectionArrowDto[])
        : [],
      connections: $state.snapshot(connections) as SaddleConnectionDto[],
      view: $state.snapshot(project.view) as ViewSettings,
      palette: $state.snapshot(project.colors) as ColorPalette,
    };
    const options: ExportOptionsDto = {
      width: Math.max(100, Math.round(width)),
      height: Math.max(100, Math.round(height)),
      include_legend: svgLegend,
      include_axes: true,
      include_frame: true,
      show_flow_arrows: showFlowArrows,
      line_scale: 1.0,
      png_scale: pngScale,
      camera: { cx: cam.cx, cy: cam.cy, scale: cam.scale },
      title: project.name,
    };
    return { sceneDto, options };
  }

  async function downloadSvg(): Promise<void> {
    const payload = buildExportPayload();
    if (!payload) return;
    try {
      const svg = await engine.exportSvg(payload.sceneDto, payload.options);
      await triggerDownload(
        new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }),
        `${slugName()}.svg`,
      );
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function downloadPdf(): Promise<void> {
    const payload = buildExportPayload();
    if (!payload) return;
    try {
      const bytes = await engine.exportPdf(payload.sceneDto, payload.options);
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      await triggerDownload(
        new Blob([copy], { type: 'application/pdf' }),
        `${slugName()}.pdf`,
      );
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function downloadTikz(): Promise<void> {
    const payload = buildExportPayload();
    if (!payload) return;
    try {
      const tex = await engine.exportTikz(payload.sceneDto, payload.options);
      await triggerDownload(
        new Blob([tex], { type: 'text/x-tex;charset=utf-8' }),
        `${slugName()}.tex`,
      );
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function downloadPng(): Promise<void> {
    const payload = buildExportPayload();
    if (!payload) return;
    try {
      const bytes = await engine.exportPng(payload.sceneDto, payload.options);
      const copy = new Uint8Array(bytes.byteLength);
      copy.set(bytes);
      await triggerDownload(
        new Blob([copy], { type: 'image/png' }),
        `${slugName()}@${pngScale}x.png`,
      );
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleFileImport(e: Event): Promise<void> {
    if (busy) return;
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    errorMsg = null;
    try {
      const text = await file.text();
      const imported = file.name.toLowerCase().endsWith('.inp')
        ? await engine.importInp(text)
        : await engine.parseProject(text);
      project = applyThemePaletteToProject(imported);
      await runStudy();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    } finally {
      input.value = '';
    }
  }

  async function handleViewChange(): Promise<void> {
    if (!Number.isFinite(project.view.projection) || project.view.projection > 0) {
      project.view.projection = 0;
    }
    if (!studyResult || busy) return;
    try {
      const v = $state.snapshot(project.view) as ViewSettings;
      const snap = await engine.projectFullScene(v);
      studyResult = snap.study;
      orbits = snap.orbits;
      separatrices = snap.separatrices;
      limitCycles = snap.limit_cycles;
      arbitraryCurves = snap.arbitrary_curves;
      isoclines = snap.isoclines;
      connections = snap.connections ?? [];
      if (showDirectionField) {
        directionField = await engine.computeDirectionField(dirFieldDensity, v);
      } else {
        directionField = [];
      }
      lcDraftPoint = null;
      lcPendingR2 = null;
      overlayKey += 1;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  function applyLightCanvasPreset(): void {
    project.colors = defaultPalette();
  }

  function applyDarkCanvasPreset(): void {
    project.colors = darkPalette();
  }

  function resetPalette(): void {
    project.colors = paletteForTheme(resolvedTheme);
  }

  function addZoomWindow(): void {
    const id = nextZoomId++;
    zoomWindows = [
      ...zoomWindows,
      {
        id,
        view: {
          kind: 'plane',
          projection: project.view.projection,
          x_min: -3,
          x_max: 3,
          y_min: -3,
          y_max: 3,
        },
      },
    ];
  }

  function closeZoomWindow(id: number): void {
    zoomWindows = zoomWindows.filter((z) => z.id !== id);
  }

  function updateZoomView(id: number, view: ViewSettings): void {
    zoomWindows = zoomWindows.map((z) => (z.id === id ? { ...z, view } : z));
  }

  async function refreshDirectionField(): Promise<void> {
    if (!studyResult || !showDirectionField) {
      directionField = [];
      return;
    }
    try {
      const v = $state.snapshot(project.view) as ViewSettings;
      directionField = await engine.computeDirectionField(dirFieldDensity, v);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  const scene = $derived({
    study: studyResult,
    orbits,
    separatrices,
    arbitraryCurves,
    isoclines,
    limitCycles,
    view: project.view,
    palette: project.colors,
    lcDraftPoint,
    directionField: showDirectionField ? directionField : [],
    showFlowArrows,
    connections,
  });

  const modeOptions: { value: StudyMode; label: string }[] = [
    { value: 'all', label: 'All (Finite + Infinite)' },
    { value: 'finite_only', label: 'Finite only' },
    { value: 'infinite_only', label: 'Infinite only' },
    { value: 'one_point', label: 'One point' },
  ];

  const viewOptions: { value: ViewKind; label: string }[] = [
    { value: 'disc', label: 'Poincaré / PL Disc' },
    { value: 'plane', label: 'Planar (x, y)' },
    { value: 'u1', label: 'Chart U1' },
    { value: 'u2', label: 'Chart U2' },
    { value: 'v1', label: 'Chart V1' },
    { value: 'v2', label: 'Chart V2' },
  ];

  const paletteKeys: { key: keyof ColorPalette; label: string }[] = [
    { key: 'background', label: 'Background' },
    { key: 'foreground', label: 'Axes / frame' },
    { key: 'orbit', label: 'Orbit' },
    { key: 'sep_stable', label: 'Sep. stable' },
    { key: 'sep_unstable', label: 'Sep. unstable' },
    { key: 'gcf', label: 'GCF' },
    { key: 'separating_curve', label: 'Sep. curve' },
    { key: 'arbitrary_curve', label: 'Arb. curve' },
    { key: 'isocline', label: 'Isocline' },
    { key: 'limit_cycle_stable', label: 'LC stable' },
    { key: 'limit_cycle_unstable', label: 'LC unstable' },
    { key: 'saddle', label: 'Saddle' },
    { key: 'node_stable', label: 'Node stable' },
    { key: 'node_unstable', label: 'Node unstable' },
    { key: 'center', label: 'Center' },
  ];

  const toolButtons: { mode: ToolMode; label: string }[] = [
    { mode: 'pan', label: 'Pan' },
    { mode: 'orbit_fwd', label: 'Orbit +' },
    { mode: 'orbit_bwd', label: 'Orbit −' },
    { mode: 'orbit_both', label: 'Orbit ±' },
    { mode: 'pick_sep', label: 'Pick Sep.' },
    { mode: 'pick_lc', label: 'LC Segment' },
  ];
</script>

<div class="shell">
  <header class="topbar">
    <div class="brand">
      <strong>P4</strong>
      {#if showBuildTooltip}
        <span class={{ 'ver-wrap': true, dismissed: versionTooltipDismissed }}>
          <button
            type="button"
            class="ver mono has-tooltip"
            aria-describedby="version-build-tooltip"
            onpointerleave={() => (versionTooltipDismissed = false)}
            onkeydown={(e) => {
              if (e.key === 'Escape') {
                versionTooltipDismissed = true;
                (e.currentTarget as HTMLButtonElement).blur();
              }
            }}
            onblur={() => (versionTooltipDismissed = false)}
          >
            v{wasmVersion}
          </button>
          <span id="version-build-tooltip" class="ver-tooltip mono" role="tooltip">
            {#if BUILD_INFO.commitSha}
              <span class="ver-tooltip-row">
                <span class="ver-tooltip-label">Commit</span>
                <span>{BUILD_INFO.commitSha}</span>
              </span>
            {/if}
            {#if commitTimestampLabel}
              <span class="ver-tooltip-row">
                <span class="ver-tooltip-label">Date</span>
                <time datetime={BUILD_INFO.commitTimestamp}>{commitTimestampLabel}</time>
              </span>
            {/if}
          </span>
        </span>
      {:else}
        <span class="ver mono">v{wasmVersion}</span>
      {/if}
      <input type="text" class="proj-name" aria-label="Project name" bind:value={project.name} />
    </div>

    <div class="actions">
      {#if examples.length > 0}
        <select
          aria-label="Load example"
          class="example-select"
          disabled={busy}
          onchange={(e) => {
            const idx = Number((e.currentTarget as HTMLSelectElement).value);
            if (!Number.isNaN(idx) && idx >= 0) loadExample(idx);
            (e.currentTarget as HTMLSelectElement).value = '';
          }}
        >
          <option value="">Examples…</option>
          {#each examples as ex, i}
            <option value={i}>{ex.name}</option>
          {/each}
        </select>
      {/if}

      <button type="button" onclick={saveJson}>Save JSON</button>
      <button type="button" disabled={busy} onclick={() => fileInputEl?.click()}>Import</button>
      <input bind:this={fileInputEl} type="file" accept=".json,.inp" hidden onchange={handleFileImport} />
      <button type="button" onclick={() => (helpOpen = true)}>Help</button>
      <button type="button" onclick={() => (aboutOpen = true)}>About</button>

      <div class="theme-switch" role="group" aria-label="Color theme">
        <button
          type="button"
          class={{ active: themePref === 'auto' }}
          aria-pressed={themePref === 'auto'}
          aria-label={`Auto (currently ${systemDark ? 'dark' : 'light'})`}
          title={`Auto (currently ${systemDark ? 'dark' : 'light'})`}
          onclick={() => (themePref = 'auto')}
        >
          <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="8" cy="8" r="6" fill="none" stroke="currentColor" stroke-width="1.5" />
            <path d="M8 2a6 6 0 0 1 0 12z" fill="currentColor" />
          </svg>
          <span>Auto</span>
        </button>
        <button
          type="button"
          class={{ active: themePref === 'light' }}
          aria-pressed={themePref === 'light'}
          title="Light theme"
          onclick={() => (themePref = 'light')}
        >
          <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="8" cy="8" r="3" fill="currentColor" />
            <path
              d="M8 1.25v1.5M8 13.25v1.5M1.25 8h1.5M13.25 8h1.5M3.22 3.22l1.06 1.06M11.72 11.72l1.06 1.06M12.78 3.22l-1.06 1.06M4.28 11.72l-1.06 1.06"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
            />
          </svg>
          <span>Light</span>
        </button>
        <button
          type="button"
          class={{ active: themePref === 'dark' }}
          aria-pressed={themePref === 'dark'}
          title="Dark theme"
          onclick={() => (themePref = 'dark')}
        >
          <svg width="13" height="13" viewBox="0 0 16 16" aria-hidden="true">
            <path
              d="M13.2 10.1A5.5 5.5 0 0 1 5.9 2.8a5.75 5.75 0 1 0 7.3 7.3z"
              fill="currentColor"
            />
          </svg>
          <span>Dark</span>
        </button>
      </div>

      {#if busy}
        <button type="button" class="danger" onclick={cancelStudy}>Cancel</button>
      {:else}
        <button type="button" class="primary" onclick={runStudy}>Run Study</button>
      {/if}
    </div>
  </header>

  <main class="workspace">
    <aside class="sidebar">
      <div class="tabs" role="tablist" aria-label="Configuration tabs">
        <button type="button" role="tab" aria-selected={sidebarTab === 'equations'} class={{ active: sidebarTab === 'equations' }} onclick={() => (sidebarTab = 'equations')}>Equations</button>
        <button type="button" role="tab" aria-selected={sidebarTab === 'piecewise'} class={{ active: sidebarTab === 'piecewise' }} onclick={() => (sidebarTab = 'piecewise')}>Piecewise</button>
        <button type="button" role="tab" aria-selected={sidebarTab === 'study'} class={{ active: sidebarTab === 'study' }} onclick={() => (sidebarTab = 'study')}>Study</button>
        <button type="button" role="tab" aria-selected={sidebarTab === 'tools'} class={{ active: sidebarTab === 'tools' }} onclick={() => (sidebarTab = 'tools')}>Tools</button>
        <button type="button" role="tab" aria-selected={sidebarTab === 'view'} class={{ active: sidebarTab === 'view' }} onclick={() => (sidebarTab = 'view')}>View</button>
      </div>

      <div class="panel-body">
        {#if sidebarTab === 'equations'}
          {#each project.vector_fields as vf, i}
            <fieldset class="card">
              <legend>
                Vector Field #{i}
                {#if project.vector_fields.length > 1}
                  <button type="button" class="small danger" onclick={() => removeVectorField(i)}>Remove</button>
                {/if}
              </legend>
              <label>dx/dt = <input type="text" class="mono" bind:value={vf.xdot} /></label>
              <label>dy/dt = <input type="text" class="mono" bind:value={vf.ydot} /></label>
              <label>GCF (0 = auto) <input type="text" class="mono" bind:value={vf.gcf} /></label>
              <div class="sub-header">
                <span>Parameters</span>
                <button type="button" class="small" onclick={() => addParam(i)}>+ Param</button>
              </div>
              {#each vf.params as p, j}
                <div class="row-3">
                  <input type="text" class="mono" aria-label="Parameter name" bind:value={p.label} placeholder="mu" />
                  <input type="text" class="mono" aria-label="Parameter value" bind:value={p.value} placeholder="0.2" />
                  <button type="button" class="small danger" onclick={() => removeParam(i, j)}>×</button>
                </div>
              {/each}
            </fieldset>
          {/each}
          <button type="button" onclick={addVectorField}>+ Add Vector Field Piece</button>
          <ParameterSliders
            vectorFields={project.vector_fields}
            refreshLimitCycles={refreshLimitCyclesOnScrub}
            isbusy={busy || paramRefreshRunning}
            onchangeparam={onParamSliderChange}
            onrefreshlcchange={(v) => (refreshLimitCyclesOnScrub = v)}
          />

        {:else if sidebarTab === 'piecewise'}
          <section class="card">
            <div class="sub-header">
              <strong>Separating Curves (f = 0)</strong>
              <button type="button" class="small" onclick={addSeparatingCurve}>+ Curve</button>
            </div>
            {#each project.separating_curves as c, i}
              <div class="row-2">
                <input type="text" class="mono" aria-label="Curve expression" bind:value={c.expr} />
                <button type="button" class="small danger" onclick={() => removeSeparatingCurve(i)}>×</button>
              </div>
            {/each}
            {#if project.separating_curves.length === 0}
              <p class="hint">No separating curves defined (smooth system).</p>
            {/if}
          </section>

          <section class="card">
            <div class="sub-header">
              <strong>VF Region Sign Assignments</strong>
              <button type="button" class="small" onclick={addRegion}>+ Region</button>
            </div>
            {#each project.vf_regions as r, i}
              <div class="row-3">
                <label>VF #<input type="number" min="0" bind:value={r.index} /></label>
                <label>
                  Signs (comma)
                  <input
                    type="text"
                    class="mono"
                    value={r.signs.join(',')}
                    onchange={(e) => {
                      r.signs = (e.currentTarget as HTMLInputElement).value
                        .split(',')
                        .map((s) => (s.trim().startsWith('-') ? -1 : 1));
                    }}
                  />
                </label>
                <button type="button" class="small danger" onclick={() => removeRegion(i)}>×</button>
              </div>
            {/each}
          </section>

        {:else if sidebarTab === 'study'}
          <div class="grid-2">
            <label class="span-2">
              Study Mode
              <select bind:value={project.study.mode}>
                {#each modeOptions as m}
                  <option value={m.value}>{m.label}</option>
                {/each}
              </select>
            </label>
            <label class="checkbox span-2">
              <input type="checkbox" bind:checked={project.study.numeric} />
              Numeric evaluation fallback
            </label>
            <label class="checkbox span-2">
              <input type="checkbox" bind:checked={project.study.test_sep} />
              Test separatrices
            </label>
            <label>Precision<input type="number" min="1" max="30" bind:value={project.study.precision} /></label>
            <label>Precision0<input type="number" min="0" max="100" bind:value={project.study.precision0} /></label>
            <label>Epsilon<input type="number" step="0.001" bind:value={project.study.epsilon} /></label>
            <label>Weakness<input type="number" min="0" max="12" bind:value={project.study.weakness_level} /></label>
            <label>Taylor lvl<input type="number" min="2" max="32" bind:value={project.study.taylor_level} /></label>
            <label>Max blow-up<input type="number" min="1" max="32" bind:value={project.study.max_level} /></label>
            <label>Weight p<input type="number" min="1" bind:value={project.study.p} /></label>
            <label>Weight q<input type="number" min="1" bind:value={project.study.q} /></label>
            {#if project.study.mode === 'one_point'}
              <label>x0<input type="number" step="0.1" bind:value={project.study.x0} /></label>
              <label>y0<input type="number" step="0.1" bind:value={project.study.y0} /></label>
            {/if}
          </div>

        {:else if sidebarTab === 'tools'}
          <section class="card">
            <strong>Orbits ({orbits.length})</strong>
            <div class="grid-2">
              <label>x<input type="number" step="0.1" bind:value={orbitX} /></label>
              <label>y<input type="number" step="0.1" bind:value={orbitY} /></label>
            </div>
            <div class="btn-row">
              <button type="button" class="small" disabled={!studyResult || busy || !!integrationError} onclick={() => integrateAt(orbitX, orbitY, 'fwd')}>Forward</button>
              <button type="button" class="small" disabled={!studyResult || busy || !!integrationError} onclick={() => integrateAt(orbitX, orbitY, 'bwd')}>Backward</button>
              <button type="button" class="small" disabled={!studyResult || busy || !!integrationError} onclick={() => integrateAt(orbitX, orbitY, 'both')}>Both</button>
              <button type="button" class="small" disabled={!studyResult || busy || orbits.length === 0 || !!integrationError} onclick={continueOrbit}>Continue</button>
              <button type="button" class="small" disabled={busy || orbits.length === 0} onclick={async () => { await engine.undoOrbit(); orbits = orbits.slice(0, -1); orbitSeeds = orbitSeeds.slice(0, -1); overlayKey += 1; }}>Undo</button>
              <button type="button" class="small danger" disabled={busy || orbits.length === 0} onclick={async () => { await engine.clearOrbits(); orbits = []; orbitSeeds = []; autoPortraitActive = false; overlayKey += 1; }}>Clear</button>
            </div>
          </section>

          <section class="card">
            <strong>Separatrices ({separatrices.length})</strong>
            <div class="btn-row">
              <button type="button" class="small primary" disabled={!studyResult || busy || !!integrationError} onclick={runAutoPortrait}>Auto Portrait</button>
              <button type="button" class="small" disabled={!studyResult || busy || !!integrationError} onclick={plotAllSeps}>Plot All Separatrices</button>
              <button type="button" class="small danger" disabled={busy || separatrices.length === 0} onclick={async () => { await engine.clearSeparatrices(); separatrices = []; connections = []; autoSepsActive = false; autoPortraitActive = false; overlayKey += 1; }}>Clear</button>
            </div>
            {#if connections.length > 0}
              <ul class="lc-list">
                {#each connections as c}
                  <li class="mono">
                    {c.kind}: #{c.from_sing}{c.kind === 'heteroclinic' ? ` → #${c.to_sing}` : ''} (d={c.min_distance.toFixed(4)})
                  </li>
                {/each}
              </ul>
            {/if}
          </section>

          <section class="card">
            <strong>Arbitrary Curve &amp; Isocline</strong>
            <label>Curve g(x, y) = 0<input type="text" class="mono" bind:value={curveExpr} /></label>
            <div class="grid-2">
              <label>Box ±<input type="number" min="0.5" step="0.5" bind:value={curveBound} /></label>
              <label>VF #<input type="number" min="0" bind:value={isoVfIndex} /></label>
            </div>
            <div class="btn-row">
              <button type="button" class="small" disabled={!studyResult || busy} onclick={plotCurve}>Plot Curve</button>
              <button type="button" class="small" disabled={busy || arbitraryCurveCount === 0} onclick={undoArbitraryCurve}>Undo</button>
              <button type="button" class="small danger" disabled={busy || arbitraryCurveCount === 0} onclick={async () => { await engine.clearArbitraryCurves(); arbitraryCurves = []; arbitraryCurveCount = 0; overlayKey += 1; }}>Clear Curves</button>
            </div>
            <label>Isocline slope k (blank = P=0)<input type="text" class="mono" bind:value={isoSlope} placeholder="0" /></label>
            <div class="btn-row">
              <button type="button" class="small" disabled={!studyResult || busy} onclick={plotIsocline}>Plot Isocline</button>
              <button type="button" class="small" disabled={busy || isoclineCount === 0} onclick={undoIsocline}>Undo</button>
              <button type="button" class="small danger" disabled={busy || isoclineCount === 0} onclick={async () => { await engine.clearIsoclines(); isoclines = []; isoclineCount = 0; overlayKey += 1; }}>Clear Iso.</button>
            </div>
          </section>

          <section class="card">
            <strong>Limit Cycles ({limitCycles.length})</strong>
            <div class="grid-2">
              <label class="span-2">
                Section coords
                <select bind:value={lcSectionMode}>
                  <option value="r2">Cartesian R² (x, y)</option>
                  <option value="view">Current view ({project.view.kind.toUpperCase()})</option>
                </select>
              </label>
              <label>x0<input type="number" step="0.1" bind:value={lcX0} /></label>
              <label>y0<input type="number" step="0.1" bind:value={lcY0} /></label>
              <label>x1<input type="number" step="0.1" bind:value={lcX1} /></label>
              <label>y1<input type="number" step="0.1" bind:value={lcY1} /></label>
              <label class="span-2">Grid samples<input type="number" min="4" max="200" bind:value={lcGrid} /></label>
            </div>
            <div class="btn-row">
              <button type="button" class="small primary" disabled={!studyResult || busy || !!integrationError} onclick={searchLimitCycles}>Search Limit Cycles</button>
              <button type="button" class="small" disabled={busy || limitCycles.length === 0} onclick={async () => { await engine.undoLimitCycle(); limitCycles = limitCycles.slice(0, -1); overlayKey += 1; }}>Undo</button>
              <button type="button" class="small danger" disabled={busy || limitCycles.length === 0} onclick={async () => { await engine.clearLimitCycles(); limitCycles = []; overlayKey += 1; }}>Clear</button>
            </div>
            {#if limitCycles.length > 0}
              <ul class="lc-list">
                {#each limitCycles as lc, i}
                  <li class="mono">
                    #{i} {lc.stability} — T={(lc.period ?? 0).toFixed(3)}, μ={lc.floquet_multiplier.toFixed(4)} @ ({lc.seed_r2[0].toFixed(2)}, {lc.seed_r2[1].toFixed(2)})
                  </li>
                {/each}
              </ul>
            {/if}
            {#if lastLcSearch}
              <ReturnMapPlot search={lastLcSearch} />
            {/if}
          </section>

          <details class="card">
            <summary><strong>Integration Parameters (RK7/8)</strong></summary>
            <div class="grid-2">
              <label>h_min<input type="number" min="1e-12" step="1e-6" class={{ 'invalid-input': !Number.isFinite(project.integration.h_min) || project.integration.h_min <= 0 || project.integration.h_min > project.integration.h_max }} bind:value={project.integration.h_min} onchange={syncIntegration} /></label>
              <label>h_max<input type="number" min="1e-12" step="0.01" class={{ 'invalid-input': !Number.isFinite(project.integration.h_max) || project.integration.h_max <= 0 || project.integration.h_min > project.integration.h_max }} bind:value={project.integration.h_max} onchange={syncIntegration} /></label>
              <label>step<input type="number" min="1e-10" step="0.001" class={{ 'invalid-input': !Number.isFinite(project.integration.step_size) || project.integration.step_size <= 0 }} bind:value={project.integration.step_size} onchange={syncIntegration} /></label>
              <label>tol<input type="number" min="1e-14" step="1e-8" class={{ 'invalid-input': !Number.isFinite(project.integration.tolerance) || project.integration.tolerance <= 0 }} bind:value={project.integration.tolerance} onchange={syncIntegration} /></label>
              <label>max pts<input type="number" min="1" max="50000" step="1" class={{ 'invalid-input': !Number.isFinite(project.integration.max_points) || project.integration.max_points < 1 || project.integration.max_points > 50000 }} bind:value={project.integration.max_points} onchange={syncIntegration} /></label>
              <label>branch h<input type="number" min="1e-10" step="1e-4" class={{ 'invalid-input': !Number.isFinite(project.integration.branch_h_min) || project.integration.branch_h_min <= 0 }} bind:value={project.integration.branch_h_min} onchange={syncIntegration} /></label>
              <label class="checkbox span-2">
                <input type="checkbox" bind:checked={project.integration.use_original_vf} onchange={syncIntegration} />
                Use original VF
              </label>
            </div>
            {#if integrationError}
              <div class="error-box" role="alert">{integrationError}</div>
            {/if}
          </details>

        {:else if sidebarTab === 'view'}
          <div class="grid-2">
            <label class="span-2">
              Projection View
              <select bind:value={project.view.kind} onchange={handleViewChange}>
                {#each viewOptions as v}
                  <option value={v.value}>{v.label}</option>
                {/each}
              </select>
            </label>
            <label class="span-2">
              Projection z-pole
              <input type="number" max="0" step="0.1" bind:value={project.view.projection} onchange={handleViewChange} />
            </label>
            <label>x min<input type="number" step="0.5" bind:value={project.view.x_min} onchange={handleViewChange} /></label>
            <label>x max<input type="number" step="0.5" bind:value={project.view.x_max} onchange={handleViewChange} /></label>
            <label>y min<input type="number" step="0.5" bind:value={project.view.y_min} onchange={handleViewChange} /></label>
            <label>y max<input type="number" step="0.5" bind:value={project.view.y_max} onchange={handleViewChange} /></label>
            <label class="checkbox span-2">
              <input type="checkbox" bind:checked={showDirectionField} onchange={refreshDirectionField} />
              Direction field (quiver)
            </label>
            <label class="span-2">
              Field density ({dirFieldDensity})
              <input
                type="range"
                min="8"
                max="28"
                step="2"
                bind:value={dirFieldDensity}
                disabled={!showDirectionField}
                onchange={refreshDirectionField}
              />
            </label>
            <label class="checkbox span-2">
              <input type="checkbox" bind:checked={showFlowArrows} />
              Trajectory flow arrows
            </label>
          </div>

          <section class="card">
            <div class="sub-header">
              <strong>Palette</strong>
              <span class="btn-row">
                <button type="button" class="small" onclick={applyLightCanvasPreset}>Light</button>
                <button type="button" class="small" onclick={applyDarkCanvasPreset}>Dark</button>
                <button type="button" class="small" onclick={resetPalette}>Reset</button>
              </span>
            </div>
            <div class="palette-grid">
              {#each paletteKeys as pk}
                <label class="color-row">
                  <input type="color" bind:value={project.colors[pk.key]} />
                  <span>{pk.label}</span>
                </label>
              {/each}
            </div>
          </section>
        {/if}
      </div>

      <footer class="status-bar">
        <div class="status-row">
          <span>{statusMsg}</span>
          {#if busy && progress !== null}<span>{Math.round(progress * 100)}%</span>{/if}
        </div>
        {#if busy && progress !== null}
          <progress value={progress} max="1"></progress>
        {/if}
        {#if errorMsg}
          <div class="error-box" role="alert">{errorMsg}</div>
        {/if}
      </footer>
    </aside>

    <section class="content">
      <div class="toolbar">
        <div class="btn-row" role="group" aria-label="Canvas click mode">
          {#each toolButtons as tb}
            <button
              type="button"
              class={{ small: true, primary: toolMode === tb.mode }}
              onclick={() => {
                toolMode = tb.mode;
                lcDraftPoint = null;
                lcPendingR2 = null;
              }}
            >
              {tb.label}
            </button>
          {/each}
        </div>

        <div class="btn-row">
          <label class="inline-check" title="Toggle normalized direction field arrows">
            <input type="checkbox" bind:checked={showDirectionField} onchange={refreshDirectionField} />
            Field
          </label>
          <label class="inline-check" title="Toggle directional arrowheads on orbits, separatrices, and limit cycles">
            <input type="checkbox" bind:checked={showFlowArrows} />
            Arrows
          </label>
          <button type="button" class="small primary" disabled={!studyResult || busy || !!integrationError} onclick={runAutoPortrait}>Auto Portrait</button>
          <button type="button" class="small" onclick={addZoomWindow}>+ Zoom View</button>
          <label class="inline-check">
            <input type="checkbox" bind:checked={svgLegend} />
            Legend
          </label>
          <button type="button" class="small" onclick={downloadSvg}>Export SVG</button>
          <button type="button" class="small" onclick={downloadPdf}>PDF</button>
          <button type="button" class="small" onclick={downloadTikz}>TikZ</button>
          <select aria-label="PNG scale" class="scale-select" bind:value={pngScale}>
            <option value={1}>1×</option>
            <option value={2}>2×</option>
            <option value={3}>3×</option>
          </select>
          <button type="button" class="small" onclick={downloadPng}>Export PNG</button>
        </div>
      </div>

      <div class="plot-area">
        <PlotCanvas
          bind:this={mainPlot}
          {scene}
          cursorLabel={toolMode === 'pan' ? 'grab' : 'crosshair'}
          onclickpoint={onCanvasClick}
        />
      </div>

      {#if zoomWindows.length > 0}
        <div class="zoom-grid">
          {#each zoomWindows as zw (zw.id)}
            <ZoomWindow
              id={zw.id}
              {engine}
              view={zw.view}
              palette={project.colors}
              {studyKey}
              {overlayKey}
              {showFlowArrows}
              onclose={closeZoomWindow}
              onupdateview={updateZoomView}
            />
          {/each}
        </div>
      {/if}

      <Legend
        palette={project.colors}
        isPiecewise={project.vector_fields.length > 1 && project.separating_curves.length > 0}
      />

      <section class="output-panel">
        <div class="tabs" role="tablist" aria-label="Study output tabs">
          <button type="button" role="tab" aria-selected={outputTab === 'singularities'} class={{ active: outputTab === 'singularities' }} onclick={() => (outputTab = 'singularities')}>
            Singularities ({studyResult?.singularities.length ?? 0})
          </button>
          <button type="button" role="tab" aria-selected={outputTab === 'fin'} class={{ active: outputTab === 'fin' }} onclick={() => (outputTab = 'fin')}>Finite Log</button>
          <button type="button" role="tab" aria-selected={outputTab === 'inf'} class={{ active: outputTab === 'inf' }} onclick={() => (outputTab = 'inf')}>Infinite Log</button>
        </div>

        {#if studyResult?.poincare_hopf || studyResult?.hamiltonian || studyResult?.bendixson_dulac || connections.length > 0}
          <div class="diag-strip" aria-label="Study diagnostics">
            {#if studyResult?.poincare_hopf}
              <span
                class={{
                  'diag-badge': true,
                  'diag-ok': studyResult.poincare_hopf.applicable && studyResult.poincare_hopf.valid,
                  'diag-warn':
                    studyResult.poincare_hopf.applicable && !studyResult.poincare_hopf.valid,
                  'diag-na': !studyResult.poincare_hopf.applicable,
                }}
                title={studyResult.poincare_hopf.note}
              >
                {#if studyResult.poincare_hopf.applicable}
                  {studyResult.poincare_hopf.valid ? '✓' : '⚠'} Poincaré–Hopf: Σ ind = {studyResult
                    .poincare_hopf.sphere_sum} (expected {studyResult.poincare_hopf.expected})
                {:else}
                  Poincaré–Hopf: N/A — {studyResult.poincare_hopf.note.replace(
                    /^Not applicable:\s*/i,
                    '',
                  )}
                {/if}
              </span>
            {/if}
            {#if studyResult?.hamiltonian}
              <span class="diag-badge diag-info mono" title="Exact Hamiltonian H(x, y) with ẋ = ∂H/∂y, ẏ = −∂H/∂x">
                H(x, y) = {studyResult.hamiltonian}
              </span>
            {/if}
            {#if studyResult?.bendixson_dulac}
              <span
                class={{
                  'diag-badge': true,
                  'diag-ok': studyResult.bendixson_dulac.no_limit_cycles,
                  'diag-na': !studyResult.bendixson_dulac.no_limit_cycles,
                }}
                title={studyResult.bendixson_dulac.summary}
              >
                {#if studyResult.bendixson_dulac.no_limit_cycles}
                  ✓ No limit cycles (div = {studyResult.bendixson_dulac.divergence_expr})
                {:else}
                  div = {studyResult.bendixson_dulac.divergence_expr}
                {/if}
              </span>
            {/if}
            {#each connections as conn}
              <span
                class="diag-badge diag-info mono"
                title="Candidate saddle connection (min distance {conn.min_distance.toFixed(4)}, tangent alignment {conn.alignment.toFixed(3)})"
              >
                {conn.kind === 'homoclinic'
                  ? `Homoclinic #${conn.from_sing}`
                  : `Heteroclinic #${conn.from_sing}→#${conn.to_sing}`}
              </span>
            {/each}
          </div>
        {/if}

        <div class="output-body">
          {#if outputTab === 'singularities'}
            {#if studyResult && studyResult.singularities.length > 0}
              <table>
                <thead>
                  <tr><th>#</th><th>Chart</th><th>Coords</th><th>Type</th><th>Stability</th><th>Index</th><th>Details</th></tr>
                </thead>
                <tbody>
                  {#each studyResult.singularities as s}
                    <tr>
                      <td>{s.index}</td>
                      <td class="mono">{s.chart}</td>
                      <td class="mono">({s.x0.toFixed(4)}, {s.y0.toFixed(4)})</td>
                      <td>{s.kind.replace('_', ' ')}</td>
                      <td>{s.stability ?? '—'}</td>
                      <td class="mono">{s.poincare_index ?? '—'}</td>
                      <td class="detail">{s.label}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {:else}
              <p class="hint">No singularities reported yet. Click <strong>Run Study</strong>.</p>
            {/if}
          {:else if outputTab === 'fin'}
            <pre class="log">{studyResult?.fin_log || 'No finite study log.'}</pre>
          {:else}
            <pre class="log">{studyResult?.inf_log || 'No infinite study log.'}</pre>
          {/if}
        </div>
      </section>
    </section>
  </main>
</div>

<HelpAboutDialogs
  {wasmVersion}
  {helpOpen}
  {aboutOpen}
  onclosehelp={() => (helpOpen = false)}
  oncloseabout={() => (aboutOpen = false)}
/>

<style>
  .shell {
    display: grid;
    grid-template-rows: auto 1fr;
    block-size: 100dvb;
  }

  .topbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.6rem;
    padding: 0.55rem 0.9rem;
    background: var(--surface);
    border-block-end: 1px solid var(--border);
  }

  .topbar > * {
    min-inline-size: 0;
  }

  .brand,
  .actions {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .ver-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
  }

  .ver {
    font-size: 0.78rem;
    padding: 0.1rem 0.4rem;
    border-radius: 999px;
    background: var(--surface-alt);
    color: var(--muted);
  }

  .ver.has-tooltip {
    border: 1px solid transparent;
    line-height: 1.4;
    cursor: default;
  }

  .ver.has-tooltip:hover,
  .ver.has-tooltip:focus-visible {
    background: var(--surface-alt);
    border-color: var(--border);
    color: var(--text);
  }

  .ver-tooltip {
    position: absolute;
    inset-block-start: calc(100% + 0.45rem);
    inset-inline-start: 0;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0.45rem 0.65rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.16);
    font-size: 0.74rem;
    line-height: 1.35;
    white-space: nowrap;
    opacity: 0;
    visibility: hidden;
    pointer-events: none;
    transform: translateY(-2px);
    transition: opacity 120ms ease, transform 120ms ease, visibility 120ms ease;
  }

  .ver-tooltip::before {
    content: '';
    position: absolute;
    inset-inline: 0;
    inset-block-end: 100%;
    block-size: 0.45rem;
  }

  .ver-wrap:not(.dismissed):hover .ver-tooltip,
  .ver-wrap:not(.dismissed):focus-within .ver-tooltip {
    opacity: 1;
    visibility: visible;
    pointer-events: auto;
    transform: translateY(0);
  }

  .ver-tooltip-row {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
  }

  .ver-tooltip-label {
    color: var(--muted);
    min-inline-size: 3.4rem;
  }

  @media (prefers-reduced-motion: reduce) {
    .ver-tooltip {
      transition: none;
      transform: none;
    }
  }

  .proj-name {
    inline-size: min(13rem, 100%);
  }

  .example-select {
    inline-size: min(11.5rem, 100%);
  }

  .theme-switch {
    display: inline-flex;
    align-items: center;
    padding: 2px;
    gap: 2px;
    border: 1px solid var(--border);
    border-radius: 7px;
    background: var(--surface-alt);
  }

  .theme-switch button {
    display: inline-flex;
    align-items: center;
    gap: 0.28rem;
    padding: 0.2rem 0.48rem;
    border: 1px solid transparent;
    border-radius: 5px;
    background: transparent;
    color: var(--muted);
    font-size: 0.78rem;
    line-height: 1.2;
  }

  .theme-switch button:hover:not(:disabled) {
    color: var(--text);
    background: color-mix(in srgb, var(--surface) 60%, transparent);
    border-color: transparent;
  }

  .theme-switch button.active {
    background: var(--surface);
    color: var(--accent);
    border-color: var(--border);
    font-weight: 600;
  }

  .workspace {
    display: grid;
    grid-template-columns: minmax(295px, 345px) 1fr;
    min-block-size: 0;
  }

  @media (max-width: 860px) {
    .shell {
      block-size: auto;
      min-block-size: 100dvb;
    }

    .workspace {
      grid-template-columns: 1fr;
      grid-template-rows: auto auto;
    }
  }

  .sidebar {
    display: flex;
    flex-direction: column;
    min-block-size: 0;
    min-inline-size: 0;
    background: var(--surface);
    border-inline-end: 1px solid var(--border);
  }

  .tabs {
    display: flex;
    gap: 0.15rem;
    padding: 0.4rem 0.45rem 0;
    border-block-end: 1px solid var(--border);
    overflow-x: auto;
  }

  .tabs button {
    border-radius: 6px 6px 0 0;
    border-block-end: none;
    background: transparent;
    font-size: 0.8rem;
    padding: 0.3rem 0.55rem;
    white-space: nowrap;
  }

  .tabs button.active {
    background: var(--surface-alt);
    color: var(--accent);
    font-weight: 600;
    border-color: var(--border);
  }

  .panel-body {
    flex: 1;
    overflow: auto;
    padding: 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
  }

  .card {
    margin: 0;
    min-inline-size: 0;
    padding: 0.55rem 0.65rem;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--bg);
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    font-size: 0.82rem;
  }

  .card legend {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.8rem;
    font-weight: 600;
  }

  details.card summary {
    cursor: pointer;
    font-size: 0.82rem;
  }

  .sub-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 0.78rem;
    color: var(--muted);
  }

  .btn-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
  }

  .row-2 {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 0.35rem;
    align-items: center;
  }

  .row-3 {
    display: grid;
    grid-template-columns: 1fr 1fr auto;
    gap: 0.35rem;
    align-items: end;
  }

  .grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.45rem;
  }

  .span-2 {
    grid-column: span 2;
  }

  .checkbox {
    flex-direction: row;
    align-items: center;
    gap: 0.45rem;
    color: var(--text);
  }

  .inline-check {
    flex-direction: row;
    align-items: center;
    gap: 0.25rem;
    font-size: 0.76rem;
    color: var(--muted);
  }

  .scale-select {
    inline-size: 3.4rem;
    padding: 0.15rem 0.25rem;
    font-size: 0.78rem;
  }

  .palette-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.35rem;
  }

  .color-row {
    flex-direction: row;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.76rem;
    color: var(--text);
  }

  .color-row input[type='color'] {
    inline-size: 1.7rem;
    block-size: 1.4rem;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: transparent;
  }

  .lc-list {
    margin: 0;
    padding-inline-start: 1.1rem;
    font-size: 0.74rem;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
  }

  .status-bar {
    padding: 0.5rem 0.7rem;
    border-block-start: 1px solid var(--border);
    font-size: 0.8rem;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .status-row {
    display: flex;
    justify-content: space-between;
    color: var(--muted);
  }

  progress {
    inline-size: 100%;
  }

  .error-box {
    color: var(--danger);
    font-size: 0.78rem;
    padding: 0.35rem 0.5rem;
    border-radius: 6px;
    border: 1px solid var(--danger);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    word-break: break-word;
  }

  .invalid-input {
    border-color: var(--danger);
    outline-color: var(--danger);
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.6rem;
    min-block-size: 0;
    min-inline-size: 0;
    overflow: auto;
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.4rem;
  }

  .plot-area {
    flex: 1 1 360px;
    min-block-size: 320px;
  }

  .zoom-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(280px, 1fr));
    gap: 0.5rem;
  }

  .output-panel {
    display: flex;
    flex-direction: column;
    max-block-size: 210px;
    min-block-size: 140px;
    border: 1px solid var(--border);
    border-radius: 10px;
    background: var(--surface);
    overflow: hidden;
  }

  .output-body {
    flex: 1;
    overflow: auto;
    padding: 0.45rem 0.65rem;
  }

  .diag-strip {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    padding: 0.3rem 0.65rem;
    border-block-end: 1px solid var(--border);
    background: var(--surface-alt);
    font-size: 0.75rem;
  }

  .diag-badge {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    border: 1px solid var(--border);
    font-weight: 500;
  }

  .diag-ok {
    color: #15803d;
    border-color: color-mix(in srgb, #15803d 45%, transparent);
    background: color-mix(in srgb, #15803d 10%, transparent);
  }

  .diag-warn {
    color: #b45309;
    border-color: color-mix(in srgb, #b45309 45%, transparent);
    background: color-mix(in srgb, #b45309 10%, transparent);
  }

  .diag-na {
    color: var(--muted);
  }

  .diag-info {
    color: #6d28d9;
    border-color: color-mix(in srgb, #7c3aed 40%, transparent);
    background: color-mix(in srgb, #7c3aed 10%, transparent);
  }

  table {
    inline-size: 100%;
    border-collapse: collapse;
    font-size: 0.78rem;
  }

  th,
  td {
    text-align: start;
    padding: 0.25rem 0.45rem;
    border-block-end: 1px solid var(--border);
    vertical-align: top;
  }

  th {
    color: var(--muted);
    font-weight: 600;
  }

  .detail {
    max-inline-size: 28rem;
    color: var(--muted);
  }

  .log {
    margin: 0;
    font-size: 0.76rem;
    white-space: pre-wrap;
    color: var(--text);
  }

  .hint {
    margin: 0.3rem 0;
    font-size: 0.8rem;
    color: var(--muted);
  }
</style>
