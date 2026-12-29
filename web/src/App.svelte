<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import EquationEditor from './components/EquationEditor.svelte';
  import HelpAboutDialogs from './components/HelpAboutDialogs.svelte';
  import Legend from './components/Legend.svelte';
  import OutputPanel from './components/OutputPanel.svelte';
  import PiecewiseEditor from './components/PiecewiseEditor.svelte';
  import PlotCanvas from './components/PlotCanvas.svelte';
  import PlotToolbar, { type ToolMode } from './components/PlotToolbar.svelte';
  import PlotToolsPanel from './components/PlotToolsPanel.svelte';
  import StudySettingsPanel from './components/StudySettingsPanel.svelte';
  import TopBar from './components/TopBar.svelte';
  import UpdateDialog from './components/UpdateDialog.svelte';
  import ViewPalettePanel from './components/ViewPalettePanel.svelte';
  import ZoomWindow from './components/ZoomWindow.svelte';
  import { CancelledError, EngineClient } from './lib/engineClient';
  import { triggerDownload } from './lib/exportSvg';
  import {
    expandOrbitSeeds,
    removeLastUndoEntry,
    removeUndoEntriesByKind,
    type OrbitSeed,
    type UndoKind,
  } from './lib/overlayHistory';
  import {
    adjustVfIndexOnRemove,
    clampVfIndex,
    syncOnAddCurve,
    syncOnRemoveCurve,
    syncOnRemoveVf,
  } from './lib/piecewiseRegions';
  import { resolveShortcut } from './lib/shortcuts';
  import {
    findSelectedSeparatrixIndex,
    formatEpsilonInput,
    nextBranchIndex,
    parseEpsilonInput,
  } from './lib/separatrixInspector';
  import { decodeProjectFromHash, encodeProjectToHash } from './lib/urlState';
  import { sanitizeViewSettings } from './lib/viewBounds';
  import {
    AUTO_CHECK_DELAY_MS,
    checkForDesktopUpdate,
    dismissVersion,
    getDesktopInfo,
    isDesktopApp,
    loadUpdatePrefs,
    markUpdateChecked,
    openExternalUrl,
    shouldAutoCheck,
    type DesktopInfo,
    type UpdateCheckResult,
  } from './lib/updater';
  import {
    clearUserPalette,
    loadUserPalette,
    parsePaletteJson,
    saveUserPalette,
    serializePaletteJson,
  } from './lib/paletteStorage';
  import {
    THEME_STORAGE_KEY,
    adaptPaletteForTheme,
    applyThemeToDocument,
    darkPalette,
    isDefaultOrLegacyPalette,
    loadThemePreference,
    normalizePalette,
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
    type SeparatrixBranchInfo,
    type SeparatrixUpdateDto,
    type StudyResult,
    type ViewSettings,
  } from './lib/types';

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
  let studyResult = $state.raw<StudyResult | null>(null);
  let studyKey = $state(0);
  let overlayKey = $state(0);
  let orbits = $state.raw<OrbitDto[]>([]);
  let separatrices = $state.raw<OrbitDto[]>([]);
  let connections = $state.raw<SaddleConnectionDto[]>([]);
  let arbitraryCurves = $state.raw<PolylineDto[]>([]);
  let arbitraryCurveCount = $state(0);
  let isoclines = $state.raw<PolylineDto[]>([]);
  let isoclineCount = $state(0);
  let limitCycles = $state.raw<LimitCycleDto[]>([]);
  let lastLcSearch = $state.raw<LimitCycleSearchDto | null>(null);
  let showDirectionField = $state(false);
  let dirFieldDensity = $state(16);
  let showFlowArrows = $state(true);
  let directionField = $state.raw<DirectionArrowDto[]>([]);
  let orbitSeeds = $state<OrbitSeed[]>([]);
  let autoPortraitActive = $state(false);
  let autoSepsActive = $state(false);
  let refreshLimitCyclesOnScrub = $state(false);
  let paramRefreshTimer: ReturnType<typeof setTimeout> | null = null;
  let paramRefreshRunning = $state(false);
  let paramRefreshPending = $state(false);

  let busy = $state(false);
  let progress = $state<number | null>(null);
  let statusMsg = $state('Ready');
  let errorMsg = $state<string | null>(null);
  let sidebarTab = $state<'equations' | 'piecewise' | 'study' | 'tools' | 'view'>('equations');
  let outputTab = $state<'singularities' | 'fin' | 'inf'>('singularities');
  let expandedPanel = $state<'none' | 'output' | 'plot'>('none');
  let toolMode = $state<ToolMode>('pan');

  function toggleOutputExpanded(): void {
    expandedPanel = expandedPanel === 'output' ? 'none' : 'output';
  }

  function togglePlotExpanded(): void {
    expandedPanel = expandedPanel === 'plot' ? 'none' : 'plot';
  }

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
  let isDesktop = $state(false);
  let desktopInfo = $state<DesktopInfo | null>(null);
  let updateCheckState = $state<'idle' | 'checking' | 'up_to_date' | 'update_available' | 'error'>('idle');
  let updateResult = $state<UpdateCheckResult | null>(null);
  let updateError = $state<string | null>(null);
  let updateDialogOpen = $state(false);
  let updateActionError = $state<string | null>(null);
  let dismissedUpdateVersion = $state<string | null>(null);
  let updateCheckTimer: ReturnType<typeof setTimeout> | null = null;
  let hoveredSingularityIndex = $state<number | null>(null);
  let selectedSingIndex = $state<number | null>(null);
  let selectedBranchIndex = $state<number | null>(null);
  let selectedBranches = $state.raw<SeparatrixBranchInfo[]>([]);
  let sepEpsilonInput = $state('0.01');
  let undoHistory: UndoKind[] = [];

  const selectedSingularity = $derived(
    selectedSingIndex === null
      ? null
      : (studyResult?.singularities.find((s) => s.index === selectedSingIndex) ?? null),
  );
  const selectedSeparatrixIndex = $derived(
    findSelectedSeparatrixIndex(separatrices, selectedSingIndex, selectedBranchIndex),
  );
  const selectedSeparatrixTarget = $derived(
    selectedSingIndex !== null && selectedBranchIndex !== null
      ? { singIndex: selectedSingIndex, branchIndex: selectedBranchIndex }
      : null,
  );

  const visibleTopBarUpdate = $derived(
    updateResult?.status === 'update_available' &&
      updateResult.latestVersion !== dismissedUpdateVersion
      ? updateResult
      : null,
  );

  // Secondary zoom windows
  let nextZoomId = 1;
  let zoomWindows = $state<{ id: number; view: ViewSettings }[]>([]);

  let mainPlot: PlotCanvas | undefined = $state();

  function loadSavedProject(theme: ResolvedTheme): Project {
    const themeDefault = paletteForTheme(theme);
    const savedUser = loadUserPalette(themeDefault);
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw) as Project;
        if (parsed && Array.isArray(parsed.vector_fields) && parsed.vector_fields.length > 0) {
          if (savedUser) {
            parsed.colors = savedUser;
          } else if (!parsed.colors || isDefaultOrLegacyPalette(parsed.colors)) {
            parsed.colors = themeDefault;
          } else {
            parsed.colors = normalizePalette(parsed.colors, themeDefault);
          }
          return parsed;
        }
      }
    } catch {
      // ignore invalid localStorage
    }
    return { ...defaultProject(), colors: savedUser ?? themeDefault };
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
      const adapted = adaptPaletteForTheme(
        untrack(() => project.colors),
        prev,
        next,
      );
      project.colors = adapted;
      if (loadUserPalette(paletteForTheme(next))) {
        saveUserPalette(adapted);
      }
    }
  });

  $effect(() => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(project));
    } catch {
      // ignore storage quota errors
    }
  });

  async function applyHashProject(hash: string): Promise<boolean> {
    const decoded = await decodeProjectFromHash(hash);
    if (!decoded) return false;
    try {
      const normalized = await engine.parseProject(JSON.stringify(decoded));
      project = applyThemePaletteToProject(normalized, false);
      isoVfIndex = 0;
      return true;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
      return false;
    }
  }

  async function runAutoUpdateCheck(info: DesktopInfo): Promise<void> {
    try {
      const res = await checkForDesktopUpdate(info);
      markUpdateChecked();
      updateResult = res;
      updateError = null;
      updateCheckState = res.status;
    } catch {
      // Keep background auto-checks silent when offline or rate-limited
      updateCheckState = 'idle';
    }
  }

  async function checkUpdatesManually(): Promise<void> {
    if (!isDesktop || updateCheckState === 'checking') return;
    updateCheckState = 'checking';
    updateError = null;
    updateActionError = null;
    try {
      const info = desktopInfo ?? (await getDesktopInfo());
      desktopInfo = info;
      const res = await checkForDesktopUpdate(info);
      markUpdateChecked();
      updateResult = res;
      updateCheckState = res.status;
      if (res.status === 'update_available') {
        dismissedUpdateVersion = null;
        aboutOpen = false;
        updateDialogOpen = true;
      }
    } catch (err) {
      updateError = err instanceof Error ? err.message : String(err);
      updateCheckState = 'error';
    }
  }

  async function handleOpenExternal(url: string): Promise<void> {
    updateActionError = null;
    try {
      await openExternalUrl(url);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      if (updateDialogOpen) {
        updateActionError = msg;
      } else {
        errorMsg = msg;
      }
    }
  }

  function handleSkipUpdateVersion(version: string): void {
    dismissVersion(version);
    dismissedUpdateVersion = version;
    updateDialogOpen = false;
  }

  onMount(async () => {
    if (isDesktopApp()) {
      isDesktop = true;
      const prefs = loadUpdatePrefs();
      dismissedUpdateVersion = prefs.dismissedVersion;
      void getDesktopInfo()
        .then((info) => {
          desktopInfo = info;
          if (shouldAutoCheck(prefs)) {
            updateCheckTimer = setTimeout(() => {
              updateCheckTimer = null;
              void runAutoUpdateCheck(info);
            }, AUTO_CHECK_DELAY_MS);
          }
        })
        .catch(() => {
          // Leave desktop update info unset if unavailable
        });
    }
    try {
      const [ver, exs] = await Promise.all([engine.version(), engine.builtinExamples()]);
      wasmVersion = ver;
      examples = exs;
      if (window.location.hash.startsWith('#p4=')) {
        const loaded = await applyHashProject(window.location.hash);
        if (loaded) {
          statusMsg = 'Loaded shared project from URL';
        }
      }
      await runStudy();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
      statusMsg = 'Initialization failed';
    }
  });

  $effect(() => {
    if (typeof window === 'undefined') return;
    const onHashChange = () => {
      if (window.location.hash.startsWith('#p4=')) {
        void applyHashProject(window.location.hash).then((ok) => {
          if (ok && !busy) {
            void runStudy();
          }
        });
      }
    };
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  });

  async function shareProjectUrl(): Promise<void> {
    try {
      const snapshot = $state.snapshot(project) as Project;
      const hash = await encodeProjectToHash(snapshot);
      window.history.replaceState(null, '', hash);
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(window.location.href).catch(() => undefined);
      }
      statusMsg = 'Share link updated in URL and copied to clipboard';
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  onDestroy(() => {
    if (paramRefreshTimer !== null) {
      clearTimeout(paramRefreshTimer);
      paramRefreshTimer = null;
    }
    if (updateCheckTimer !== null) {
      clearTimeout(updateCheckTimer);
      updateCheckTimer = null;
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
    hoveredSingularityIndex = null;
    selectedSingIndex = null;
    selectedBranchIndex = null;
    selectedBranches = [];
    sepEpsilonInput = formatEpsilonInput(project.study.epsilon);
    undoHistory = [];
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

  function cancelPendingParamRefresh(): void {
    if (paramRefreshTimer !== null) {
      clearTimeout(paramRefreshTimer);
      paramRefreshTimer = null;
    }
    paramRefreshPending = false;
  }

  async function runStudy(): Promise<void> {
    if (busy) return;
    cancelPendingParamRefresh();
    busy = true;
    errorMsg = null;
    progress = 0;
    statusMsg = 'Starting study...';
    clearOverlays();
    try {
      project.view = sanitizeViewSettings($state.snapshot(project.view) as ViewSettings);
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
    cancelPendingParamRefresh();
    engine.cancel();
    busy = false;
    studyResult = null;
    studyKey = 0;
    clearOverlays();
    statusMsg = 'Cancelled';
  }

  function applyThemePaletteToProject(nextProj: Project, preserveUserPalette = false): Project {
    const themeDef = paletteForTheme(resolvedTheme);
    const savedUser = loadUserPalette(themeDef);
    if (preserveUserPalette) {
      return { ...nextProj, colors: savedUser ?? themeDef };
    }
    if (!nextProj.colors || isDefaultOrLegacyPalette(nextProj.colors)) {
      return { ...nextProj, colors: savedUser ?? themeDef };
    }
    return { ...nextProj, colors: normalizePalette(nextProj.colors, themeDef) };
  }

  function handleColorChange(key: keyof ColorPalette, value: string): void {
    const next: ColorPalette = { ...project.colors, [key]: value };
    project.colors = next;
    saveUserPalette(next);
  }

  function applyLightPreset(): void {
    const next = defaultPalette();
    project.colors = next;
    saveUserPalette(next);
  }

  function applyDarkPreset(): void {
    const next = darkPalette();
    project.colors = next;
    saveUserPalette(next);
  }

  function resetPalette(): void {
    clearUserPalette();
    project.colors = paletteForTheme(resolvedTheme);
  }

  async function savePaletteFile(): Promise<void> {
    try {
      const json = serializePaletteJson($state.snapshot(project.colors) as ColorPalette);
      await triggerDownload(
        new Blob([json], { type: 'application/json' }),
        'p4-palette.json',
      );
      statusMsg = 'Saved custom palette JSON';
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function loadPaletteFile(file: File): Promise<void> {
    errorMsg = null;
    try {
      const text = await file.text();
      const parsed = parsePaletteJson(text, paletteForTheme(resolvedTheme));
      project.colors = parsed;
      saveUserPalette(parsed);
      statusMsg = `Loaded custom palette from ${file.name}`;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function loadExample(idx: number): Promise<void> {
    if (busy) return;
    const ex = examples[idx];
    if (!ex) return;
    cancelPendingParamRefresh();
    project = applyThemePaletteToProject(structuredClone($state.snapshot(ex)) as Project, true);
    isoVfIndex = 0;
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
      const newSeeds = expandOrbitSeeds(x, y, mode);
      const added: OrbitDto[] = [];
      for (const seed of newSeeds) {
        added.push(await engine.integrateOrbit(seed.x, seed.y, seed.dir, view));
      }
      orbits = [...orbits, ...added];
      orbitSeeds = [...orbitSeeds, ...newSeeds];
      for (let i = 0; i < added.length; i += 1) {
        undoHistory.push('orbit');
      }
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

  async function refreshSelectedBranches(): Promise<void> {
    if (!studyResult || selectedSingIndex === null) {
      selectedBranches = [];
      return;
    }
    try {
      const branches = await engine.listSingularityBranches(selectedSingIndex);
      selectedBranches = branches;
      if (branches.length === 0) {
        selectedBranchIndex = null;
      } else if (
        selectedBranchIndex === null ||
        !branches.some((b) => b.branch_index === selectedBranchIndex)
      ) {
        selectedBranchIndex = branches[0].branch_index;
        sepEpsilonInput = formatEpsilonInput(branches[0].active_epsilon);
      }
    } catch {
      selectedBranches = [];
    }
  }

  function applySeparatrixUpdate(upd: SeparatrixUpdateDto): void {
    separatrices = upd.separatrices;
    connections = upd.connections;
    selectedBranches = upd.branches;
    overlayKey += 1;
  }

  async function selectSingularityForSep(singIndex: number): Promise<void> {
    if (!studyResult || busy) return;
    errorMsg = null;
    try {
      const branches = await engine.listSingularityBranches(singIndex);
      selectedSingIndex = singIndex;
      selectedBranches = branches;
      if (branches.length > 0) {
        selectedBranchIndex = branches[0].branch_index;
        sepEpsilonInput = formatEpsilonInput(branches[0].active_epsilon);
      } else {
        selectedBranchIndex = null;
        sepEpsilonInput = formatEpsilonInput(project.study.epsilon);
      }
      sidebarTab = 'tools';
      if (expandedPanel === 'output') {
        expandedPanel = 'none';
      }
      statusMsg =
        branches.length > 0
          ? `Selected singularity #${singIndex} (${branches.length} branch${branches.length === 1 ? '' : 'es'})`
          : `Singularity #${singIndex} has no separatrix branches`;
    } catch (err) {
      if (!(err instanceof CancelledError)) {
        errorMsg = err instanceof Error ? err.message : String(err);
      }
    }
  }

  function closeSepInspector(): void {
    selectedSingIndex = null;
    selectedBranchIndex = null;
    selectedBranches = [];
  }

  function selectBranch(branchIndex: number): void {
    selectedBranchIndex = branchIndex;
    const info = selectedBranches.find((b) => b.branch_index === branchIndex);
    if (info) {
      sepEpsilonInput = formatEpsilonInput(info.active_epsilon);
    }
  }

  async function integrateSelectedBranch(targetBranchIndex?: number): Promise<void> {
    if (!studyResult || busy || selectedSingIndex === null) return;
    const bIdx = targetBranchIndex ?? selectedBranchIndex;
    if (bIdx === null) return;
    const eps = parseEpsilonInput(sepEpsilonInput);
    if (eps === null) {
      errorMsg = 'Separatrix epsilon must be a positive finite number.';
      return;
    }
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = `Integrating branch #${bIdx + 1} of singularity #${selectedSingIndex}...`;
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const upd = await engine.plotSingleSeparatrix(selectedSingIndex, bIdx, eps, view);
      selectedBranchIndex = bIdx;
      autoSepsActive = false;
      autoPortraitActive = false;
      applySeparatrixUpdate(upd);
      const info = upd.branches.find((b) => b.branch_index === bIdx);
      statusMsg = info
        ? `Branch #${bIdx + 1} (#${selectedSingIndex}): ${info.point_count} pts (${info.stop_reason ?? 'done'})`
        : `Plotted branch #${bIdx + 1} of singularity #${selectedSingIndex}`;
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

  async function continueSelectedBranch(): Promise<void> {
    if (!studyResult || busy || selectedSingIndex === null || selectedBranchIndex === null) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = `Continuing branch #${selectedBranchIndex + 1} of singularity #${selectedSingIndex}...`;
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const upd = await engine.continueSeparatrixBranch(
        selectedSingIndex,
        selectedBranchIndex,
        view,
      );
      applySeparatrixUpdate(upd);
      const info = upd.branches.find((b) => b.branch_index === selectedBranchIndex);
      statusMsg = info
        ? `Continued branch #${selectedBranchIndex + 1} (#${selectedSingIndex}): ${info.point_count} pts (${info.stop_reason ?? 'done'})`
        : `Continued branch #${selectedBranchIndex + 1}`;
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

  function selectNextBranch(): void {
    const nextIdx = nextBranchIndex(selectedBranchIndex, selectedBranches.length);
    if (nextIdx === null) return;
    selectBranch(nextIdx);
  }

  async function integrateNextBranch(): Promise<void> {
    const nextIdx = nextBranchIndex(selectedBranchIndex, selectedBranches.length);
    if (nextIdx === null) return;
    await integrateSelectedBranch(nextIdx);
  }

  async function removeSelectedBranch(): Promise<void> {
    if (!studyResult || busy || selectedSingIndex === null || selectedBranchIndex === null) return;
    busy = true;
    progress = null;
    errorMsg = null;
    try {
      const view = $state.snapshot(project.view) as ViewSettings;
      const upd = await engine.removeSeparatrixBranch(
        selectedSingIndex,
        selectedBranchIndex,
        view,
      );
      applySeparatrixUpdate(upd);
      statusMsg = `Removed branch #${selectedBranchIndex + 1} of singularity #${selectedSingIndex}`;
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

  async function plotAllSepsForSelectedSingularity(): Promise<void> {
    if (!studyResult || busy || selectedSingIndex === null) return;
    busy = true;
    progress = null;
    errorMsg = null;
    statusMsg = `Integrating all separatrices for singularity #${selectedSingIndex}...`;
    try {
      if (!(await syncIntegration())) {
        statusMsg = 'Invalid integration parameters';
        return;
      }
      const view = $state.snapshot(project.view) as ViewSettings;
      const seps = await engine.plotSingularitySeparatrices(selectedSingIndex, view);
      const snap = await engine.projectFullScene(view);
      separatrices = snap.separatrices;
      connections = snap.connections ?? [];
      selectedBranches = await engine.listSingularityBranches(selectedSingIndex);
      autoSepsActive = false;
      autoPortraitActive = false;
      overlayKey += 1;
      statusMsg = `Plotted ${seps.length} separatrix branch(es) for singularity #${selectedSingIndex}`;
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
      await refreshSelectedBranches();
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
      undoHistory = removeUndoEntriesByKind(undoHistory, 'orbit');
      await refreshSelectedBranches();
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
      undoHistory.push('curve');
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
      undoHistory = removeLastUndoEntry(undoHistory, 'curve');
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
      const vfIdx = clampVfIndex(isoVfIndex, project.vector_fields.length);
      isoVfIndex = vfIdx;
      const lines = await engine.computeIsoclines(vfIdx, slope, [-b, b, -b, b], view);
      isoclines = [...isoclines, ...lines];
      isoclineCount += 1;
      undoHistory.push('isocline');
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
      undoHistory = removeLastUndoEntry(undoHistory, 'isocline');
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
      for (let i = 0; i < result.cycles.length; i += 1) {
        undoHistory.push('limit_cycle');
      }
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
      errorMsg = null;
      statusMsg = 'Selecting singularity...';
      try {
        const view = $state.snapshot(project.view) as ViewSettings;
        const idx = await engine.findNearestSingularity(pt.u, pt.v, view);
        if (idx === null) {
          statusMsg = 'No singularity near click';
          return;
        }
        await selectSingularityForSep(idx);
      } catch (err) {
        if (err instanceof CancelledError) {
          statusMsg = 'Cancelled';
        } else {
          errorMsg = err instanceof Error ? err.message : String(err);
          statusMsg = 'Error';
        }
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
    if (busy || paramRefreshRunning) {
      paramRefreshPending = true;
      return;
    }
    busy = true;
    paramRefreshRunning = true;
    errorMsg = null;
    try {
      project.view = sanitizeViewSettings($state.snapshot(project.view) as ViewSettings);
      const snapshot = $state.snapshot(project) as Project;
      const view = $state.snapshot(project.view) as ViewSettings;
      const res = await engine.study(snapshot);
      studyResult = res;
      studyKey += 1;
      // Replacing the backend Session drops curves, isoclines, drafts, and prior undo entries.
      arbitraryCurves = [];
      arbitraryCurveCount = 0;
      isoclines = [];
      isoclineCount = 0;
      lcDraftPoint = null;
      lcPendingR2 = null;
      hoveredSingularityIndex = null;
      selectedSingIndex = null;
      selectedBranchIndex = null;
      selectedBranches = [];
      const nextUndo: UndoKind[] = [];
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
        const activeSeeds = orbitSeeds.slice(-32);
        const reOrbits: OrbitDto[] = [];
        for (const seed of activeSeeds) {
          reOrbits.push(await engine.integrateOrbit(seed.x, seed.y, seed.dir, view));
          nextUndo.push('orbit');
        }
        orbits = reOrbits;
        orbitSeeds = activeSeeds;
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
        for (let i = 0; i < lcRes.cycles.length; i += 1) {
          nextUndo.push('limit_cycle');
        }
      } else {
        limitCycles = [];
      }
      undoHistory = nextUndo;
      overlayKey += 1;
      statusMsg = `Updated — ${res.singularities.length} singularities`;
    } catch (err) {
      if (!(err instanceof CancelledError)) {
        errorMsg = err instanceof Error ? err.message : String(err);
      }
    } finally {
      busy = false;
      paramRefreshRunning = false;
    }
  }

  $effect(() => {
    if (!busy && !paramRefreshRunning && paramRefreshPending) {
      paramRefreshPending = false;
      void refreshAfterParamChange();
    }
  });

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
      await triggerDownload(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }), `${slugName()}.svg`);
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
      await triggerDownload(new Blob([copy], { type: 'application/pdf' }), `${slugName()}.pdf`);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function downloadTikz(): Promise<void> {
    const payload = buildExportPayload();
    if (!payload) return;
    try {
      const tex = await engine.exportTikz(payload.sceneDto, payload.options);
      await triggerDownload(new Blob([tex], { type: 'text/x-tex;charset=utf-8' }), `${slugName()}.tex`);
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
      await triggerDownload(new Blob([copy], { type: 'image/png' }), `${slugName()}@${pngScale}x.png`);
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleFileImport(file: File): Promise<void> {
    if (busy) return;
    cancelPendingParamRefresh();
    errorMsg = null;
    try {
      const text = await file.text();
      const isInp = file.name.toLowerCase().endsWith('.inp');
      const imported = isInp
        ? await engine.importInp(text)
        : await engine.parseProject(text);
      project = applyThemePaletteToProject(imported, isInp);
      isoVfIndex = 0;
      await runStudy();
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
  }

  async function handleViewChange(): Promise<void> {
    project.view = sanitizeViewSettings($state.snapshot(project.view) as ViewSettings);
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
      directionField = showDirectionField
        ? await engine.computeDirectionField(dirFieldDensity, v)
        : [];
      lcDraftPoint = null;
      lcPendingR2 = null;
      overlayKey += 1;
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err);
    }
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

  async function undoOrbit(): Promise<void> {
    if (!studyResult || busy || orbits.length === 0) return;
    busy = true;
    progress = null;
    errorMsg = null;
    try {
      await engine.undoOrbit();
      orbits = orbits.slice(0, -1);
      orbitSeeds = orbitSeeds.slice(0, -1);
      undoHistory = removeLastUndoEntry(undoHistory, 'orbit');
      overlayKey += 1;
      statusMsg = 'Removed last orbit';
    } catch (err) {
      if (!(err instanceof CancelledError)) {
        errorMsg = err instanceof Error ? err.message : String(err);
      }
    } finally {
      busy = false;
    }
  }

  async function undoLimitCycle(): Promise<void> {
    if (!studyResult || busy || limitCycles.length === 0) return;
    busy = true;
    progress = null;
    errorMsg = null;
    try {
      await engine.undoLimitCycle();
      limitCycles = limitCycles.slice(0, -1);
      undoHistory = removeLastUndoEntry(undoHistory, 'limit_cycle');
      overlayKey += 1;
      statusMsg = 'Removed last limit cycle';
    } catch (err) {
      if (!(err instanceof CancelledError)) {
        errorMsg = err instanceof Error ? err.message : String(err);
      }
    } finally {
      busy = false;
    }
  }

  async function undoLastOverlay(): Promise<void> {
    if (busy || undoHistory.length === 0) return;
    const last = undoHistory[undoHistory.length - 1];
    if (last === 'orbit') {
      await undoOrbit();
    } else if (last === 'curve') {
      await undoArbitraryCurve();
    } else if (last === 'isocline') {
      await undoIsocline();
    } else if (last === 'limit_cycle') {
      await undoLimitCycle();
    }
  }

  $effect(() => {
    if (typeof window === 'undefined') return;
    const onKeyDown = (e: KeyboardEvent) => {
      const action = resolveShortcut({
        key: e.key,
        ctrlKey: e.ctrlKey,
        metaKey: e.metaKey,
        altKey: e.altKey,
        shiftKey: e.shiftKey,
        target: e.target as { tagName?: string; isContentEditable?: boolean } | null,
      });
      if (!action) return;
      switch (action) {
        case 'reset_view':
          mainPlot?.resetView();
          break;
        case 'undo':
          e.preventDefault();
          void undoLastOverlay();
          break;
        case 'auto_portrait':
          if (studyResult && !busy && !integrationError) void runAutoPortrait();
          break;
        case 'toggle_field':
          showDirectionField = !showDirectionField;
          void refreshDirectionField();
          break;
        case 'help':
          helpOpen = true;
          break;
        case 'escape':
          helpOpen = false;
          aboutOpen = false;
          updateDialogOpen = false;
          expandedPanel = 'none';
          toolMode = 'pan';
          lcDraftPoint = null;
          lcPendingR2 = null;
          break;
        case 'tool:pan':
          toolMode = 'pan';
          break;
        case 'tool:orbit_fwd':
          toolMode = 'orbit_fwd';
          break;
        case 'tool:orbit_bwd':
          toolMode = 'orbit_bwd';
          break;
        case 'tool:orbit_both':
          toolMode = 'orbit_both';
          break;
        case 'tool:pick_sep':
          toolMode = 'pick_sep';
          break;
        case 'tool:pick_lc':
          toolMode = 'pick_lc';
          break;
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  });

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
    highlightedSingularityIndex: hoveredSingularityIndex,
    selectedSeparatrixIndex,
  });
</script>

<div class="shell">
  <TopBar
    {wasmVersion}
    projectName={project.name}
    {examples}
    {busy}
    {themePref}
    {systemDark}
    availableUpdate={visibleTopBarUpdate}
    onopenupdate={() => {
      updateActionError = null;
      updateDialogOpen = true;
    }}
    onprojectnamechange={(name) => (project.name = name)}
    onloadexample={loadExample}
    onsavejson={saveJson}
    onshare={shareProjectUrl}
    onimportfile={handleFileImport}
    onopenhelp={() => (helpOpen = true)}
    onopenabout={() => (aboutOpen = true)}
    onthemechange={(pref) => (themePref = pref)}
    onrunstudy={runStudy}
    oncancelstudy={cancelStudy}
  />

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
          <EquationEditor
            bind:vectorFields={project.vector_fields}
            {refreshLimitCyclesOnScrub}
            isbusy={busy || paramRefreshRunning}
            onaddvf={() => project.vector_fields.push({ xdot: 'x', ydot: '-y', gcf: '0', params: [] })}
            onremovevf={(i) => {
              if (project.vector_fields.length > 1) {
                project.vector_fields.splice(i, 1);
                syncOnRemoveVf(project, i);
                isoVfIndex = adjustVfIndexOnRemove(isoVfIndex, i, project.vector_fields.length);
              }
            }}
            onaddparam={(vfIdx) => project.vector_fields[vfIdx].params.push({ label: 'a', value: '1' })}
            onremoveparam={(vfIdx, pIdx) => project.vector_fields[vfIdx].params.splice(pIdx, 1)}
            onchangeparam={onParamSliderChange}
            onrefreshlcchange={(v) => (refreshLimitCyclesOnScrub = v)}
          />
        {:else if sidebarTab === 'piecewise'}
          <PiecewiseEditor
            bind:separatingCurves={project.separating_curves}
            bind:vfRegions={project.vf_regions}
            bind:curveRegions={project.curve_regions}
            vfCount={project.vector_fields.length}
            onaddcurve={() => {
              project.separating_curves.push({ expr: 'x', num_points: 400 });
              syncOnAddCurve(project);
            }}
            onremovecurve={(i) => {
              project.separating_curves.splice(i, 1);
              syncOnRemoveCurve(project, i);
            }}
            onaddregion={() => project.vf_regions.push({ index: 0, signs: project.separating_curves.map(() => 1) })}
            onremoveregion={(i) => project.vf_regions.splice(i, 1)}
            onaddcurveregion={() =>
              project.curve_regions.push({
                index: 0,
                signs: project.separating_curves.map((_, idx) => (idx === 0 ? 0 : 1)),
              })}
            onremovecurveregion={(i) => project.curve_regions.splice(i, 1)}
          />
        {:else if sidebarTab === 'study'}
          <StudySettingsPanel bind:study={project.study} />
        {:else if sidebarTab === 'tools'}
          <PlotToolsPanel
            hasStudy={!!studyResult}
            {busy}
            {integrationError}
            bind:integration={project.integration}
            palette={project.colors}
            orbitsCount={orbits.length}
            separatricesCount={separatrices.length}
            {connections}
            {selectedSingularity}
            {selectedBranches}
            {selectedBranchIndex}
            bind:sepEpsilonInput
            {arbitraryCurveCount}
            {isoclineCount}
            {limitCycles}
            {lastLcSearch}
            vfCount={project.vector_fields.length}
            viewKind={project.view.kind}
            bind:orbitX
            bind:orbitY
            bind:curveExpr
            bind:curveBound
            bind:isoVfIndex
            bind:isoSlope
            bind:lcX0
            bind:lcY0
            bind:lcX1
            bind:lcY1
            bind:lcGrid
            bind:lcSectionMode
            onintegrate={integrateAt}
            oncontinueorbit={continueOrbit}
            onundoorbit={undoOrbit}
            onclearorbits={async () => { await engine.clearOrbits(); orbits = []; orbitSeeds = []; autoPortraitActive = false; undoHistory = undoHistory.filter((k) => k !== 'orbit'); overlayKey += 1; }}
            onautoportrait={runAutoPortrait}
            onplotallseps={plotAllSeps}
            onclearseps={async () => { await engine.clearSeparatrices(); separatrices = []; connections = []; autoSepsActive = false; autoPortraitActive = false; await refreshSelectedBranches(); overlayKey += 1; }}
            onclosesepsinspector={closeSepInspector}
            onselectbranch={selectBranch}
            onintegratebranch={() => integrateSelectedBranch()}
            oncontinuebranch={continueSelectedBranch}
            onselectnextbranch={selectNextBranch}
            onintegratenextbranch={integrateNextBranch}
            onremovebranch={removeSelectedBranch}
            onplotallforpoint={plotAllSepsForSelectedSingularity}
            onplotcurve={plotCurve}
            onundocurve={undoArbitraryCurve}
            onclearcurves={async () => { await engine.clearArbitraryCurves(); arbitraryCurves = []; arbitraryCurveCount = 0; undoHistory = undoHistory.filter((k) => k !== 'curve'); overlayKey += 1; }}
            onplotisocline={plotIsocline}
            onundoisocline={undoIsocline}
            onclearisoclines={async () => { await engine.clearIsoclines(); isoclines = []; isoclineCount = 0; undoHistory = undoHistory.filter((k) => k !== 'isocline'); overlayKey += 1; }}
            onsearchlc={searchLimitCycles}
            onundolc={undoLimitCycle}
            onclearlc={async () => { await engine.clearLimitCycles(); limitCycles = []; lastLcSearch = null; undoHistory = undoHistory.filter((k) => k !== 'limit_cycle'); overlayKey += 1; }}
            onsyncintegration={syncIntegration}
          />
        {:else if sidebarTab === 'view'}
          <ViewPalettePanel
            bind:view={project.view}
            colors={project.colors}
            bind:showDirectionField
            bind:dirFieldDensity
            bind:showFlowArrows
            onviewchange={handleViewChange}
            onrefreshdirectionfield={refreshDirectionField}
            oncolorchange={handleColorChange}
            onapplylightpreset={applyLightPreset}
            onapplydarkpreset={applyDarkPreset}
            onresetpalette={resetPalette}
            onsavepalette={savePaletteFile}
            onloadpalette={loadPaletteFile}
          />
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

    <section
      class={{
        content: true,
        'output-expanded': expandedPanel === 'output',
        'plot-expanded': expandedPanel === 'plot',
      }}
    >
      <div class="plot-chrome">
        <PlotToolbar
          {toolMode}
          bind:showDirectionField
          bind:showFlowArrows
          bind:svgLegend
          bind:pngScale
          hasStudy={!!studyResult}
          {busy}
          {integrationError}
          onselecttool={(mode) => {
            toolMode = mode;
            lcDraftPoint = null;
            lcPendingR2 = null;
          }}
          ontogglefield={refreshDirectionField}
          onautoportrait={runAutoPortrait}
          onaddzoom={addZoomWindow}
          onexportsvg={downloadSvg}
          onexportpdf={downloadPdf}
          onexporttikz={downloadTikz}
          onexportpng={downloadPng}
        />
      </div>

      <div class="plot-area">
        <PlotCanvas
          bind:this={mainPlot}
          {scene}
          cursorLabel={toolMode === 'pan' ? 'grab' : 'crosshair'}
          expanded={expandedPanel === 'plot'}
          ontoggleexpand={togglePlotExpanded}
          onclickpoint={onCanvasClick}
          onhoversingularity={(idx) => (hoveredSingularityIndex = idx)}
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
              highlightedSingularityIndex={hoveredSingularityIndex}
              {selectedSeparatrixTarget}
              onhoversingularity={(idx) => (hoveredSingularityIndex = idx)}
              onclose={(id) => (zoomWindows = zoomWindows.filter((z) => z.id !== id))}
              onupdateview={(id, view) => (zoomWindows = zoomWindows.map((z) => (z.id === id ? { ...z, view } : z)))}
            />
          {/each}
        </div>
      {/if}

      <div class="plot-chrome">
        <Legend
          palette={project.colors}
          isPiecewise={project.vector_fields.length > 1 && project.separating_curves.length > 0}
          singInf={studyResult?.sing_inf ?? false}
        />
      </div>

      <div class="output-wrap">
        <OutputPanel
          {studyResult}
          {connections}
          bind:outputTab
          expanded={expandedPanel === 'output'}
          ontoggleexpand={toggleOutputExpanded}
          highlightedSingularityIndex={hoveredSingularityIndex}
          selectedSingularityIndex={selectedSingIndex}
          onhoversingularity={(idx) => (hoveredSingularityIndex = idx)}
          onselectsep={(idx) => void selectSingularityForSep(idx)}
        />
      </div>
    </section>
  </main>
</div>

<HelpAboutDialogs
  {wasmVersion}
  {helpOpen}
  {aboutOpen}
  {isDesktop}
  {updateCheckState}
  {updateResult}
  {updateError}
  oncheckupdates={checkUpdatesManually}
  onopenupdate={() => {
    aboutOpen = false;
    updateActionError = null;
    updateDialogOpen = true;
  }}
  onopenexternal={handleOpenExternal}
  onclosehelp={() => (helpOpen = false)}
  oncloseabout={() => (aboutOpen = false)}
/>

<UpdateDialog
  open={updateDialogOpen}
  update={updateResult?.status === 'update_available' ? updateResult : null}
  {desktopInfo}
  downloadError={updateActionError}
  ondownload={handleOpenExternal}
  onskipversion={handleSkipUpdateVersion}
  onclose={() => {
    updateDialogOpen = false;
    updateActionError = null;
  }}
/>

<style>
  .shell {
    display: grid;
    grid-template-rows: auto 1fr;
    block-size: 100dvb;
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

  .panel-body {
    flex: 1;
    overflow: auto;
    padding: 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.6rem;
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

  .content {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.6rem;
    min-block-size: 0;
    min-inline-size: 0;
    overflow: auto;
  }

  .content.output-expanded :is(.plot-chrome, .plot-area, .zoom-grid) {
    display: none;
  }

  .content.output-expanded .output-wrap {
    flex: 1;
    min-block-size: 0;
    display: flex;
    flex-direction: column;
  }

  .content.plot-expanded .output-wrap {
    display: none;
  }

  @media (max-width: 860px) {
    .content.output-expanded .output-wrap {
      min-block-size: 70dvb;
    }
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
</style>
