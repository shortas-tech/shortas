import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ChevronLeft, Copy, Edit, FolderInput, Plus, QrCode, Trash2 } from 'lucide-react';
import { useLocation, useNavigate } from 'react-router-dom';
import { apiService, CreateRouteDto, DomainDto, RouteDto, WorkspaceDto } from '../../services/api';
import { useAlert } from '../../contexts/AlertContext';
import { useWorkspace } from '../../contexts/WorkspaceContext';
import { useEntitlement, useWorkspaceSuspended } from '../../hooks/useEntitlement';
import { useAnalyticsPaused } from '../../hooks/useAnalyticsPaused';
import LoadingSpinner from '../LoadingSpinner';
import RouteForm from '../RouteForm';
import QRCodeDesigner from '../QRCodeDesigner';
import { LockMark, SuspendedWorkspaceHint, UpgradeHint } from '../plans/PlanHints';
import { isMenuOpen } from '../../utils/openMenu';
import '../DesignSystem.css';
import './RoutesPage.css';
import RouteDetail from './RouteDetail';
import RoutesList, { RoutesLayout } from './RoutesList';
import RoutesRail from './RoutesRail';
import { MenuGroup } from '../ActionsMenu';
import { LoadError } from '../LedgerSection';
import MoveRouteDialog from './MoveRouteDialog';
import { useRoutesPage } from './useRoutesPage';
import {
  ClicksPeriod,
  DEFAULT_ROUTES_QUERY,
  moveTargets,
  RoutesQuery,
  shortUrl,
} from './routeHelpers';

export type RoutesView = 'list' | 'new' | 'detail' | 'edit' | 'qr';

// Maps a /routes/* pathname to the view it addresses. Returns null for
// paths that don't correspond to any view (the page redirects to /routes).
export const parseRoutesPath = (
  pathname: string
): { view: RoutesView; routeId: string | null } | null => {
  const rest = pathname.replace(/^\/routes\/?/, '').replace(/\/+$/, '');
  if (!rest) return { view: 'list', routeId: null };
  const parts = rest.split('/');
  if (parts.length === 1) {
    if (parts[0] === 'new') return { view: 'new', routeId: null };
    return { view: 'detail', routeId: decodeURIComponent(parts[0]) };
  }
  if (parts.length === 2 && (parts[1] === 'edit' || parts[1] === 'qr')) {
    return { view: parts[1], routeId: decodeURIComponent(parts[0]) };
  }
  return null;
};

/** The query parameter listing the routes being compared, comma-separated. */
export const COMPARE_PARAM = 'compare';

// The ids of the routes being compared, in order and without duplicates, or
// null when the URL compares fewer than two routes.
export const parseCompare = (search: string): string[] | null => {
  const raw = search
    .replace(/^\?/, '')
    .split('&')
    .find((pair) => pair.startsWith(`${COMPARE_PARAM}=`));
  if (!raw) return null;
  const ids: string[] = [];
  for (const part of raw.slice(COMPARE_PARAM.length + 1).split(',')) {
    let id: string;
    try {
      id = decodeURIComponent(part).trim();
    } catch {
      continue;
    }
    if (id && !ids.includes(id)) ids.push(id);
  }
  return ids.length >= 2 ? ids : null;
};

export const routePath = (id: string, sub?: 'edit' | 'qr', compareIds?: string[] | null) =>
  `/routes/${encodeURIComponent(id)}${sub ? `/${sub}` : ''}` +
  (compareIds && compareIds.length >= 2
    ? `?${COMPARE_PARAM}=${compareIds.map(encodeURIComponent).join(',')}`
    : '');

export const LAYOUT_STORAGE_KEY = 'shortas.routesLayout';

/** The route list layout chosen last time; the list unless the grid was chosen. */
const readLayout = (): RoutesLayout => {
  try {
    return localStorage.getItem(LAYOUT_STORAGE_KEY) === 'grid' ? 'grid' : 'list';
  } catch {
    return 'list';
  }
};

const routeHref = (route: RouteDto) => (route.id ? routePath(route.id) : '/routes');

const NO_IDS: string[] = [];

const RoutesPage: React.FC = () => {
  const { workspaces, currentWorkspaceId, loading: workspacesLoading, refreshWorkspaces, refreshEntitlements } = useWorkspace();
  // The Owner's plan suspended this workspace: routes stay served, but read-only.
  const readOnly = useWorkspaceSuspended();
  // The Owner's plan allows no more routes across their workspaces.
  const routeLimit = useEntitlement('routes');
  const currentWorkspace = workspaces.find((w) => w.id === currentWorkspaceId);
  const isOwner = currentWorkspace?.user_role === 'Owner';
  const workspaceName = currentWorkspace?.name;
  // The Owner is over their monthly click limit: no charts or counts until it resets.
  const analyticsPaused = useAnalyticsPaused();
  const { showToast, showConfirm } = useAlert();
  const navigate = useNavigate();
  const location = useLocation();

  // The URL is the single source of truth for which view is shown.
  const parsedPath = parseRoutesPath(location.pathname);
  const view: RoutesView = parsedPath?.view ?? 'list';
  const routeId = parsedPath?.routeId ?? null;
  const isEditing = view === 'new' || view === 'edit';
  const hasDetail = view !== 'list';
  // A comparison is addressed by ?compare= on a route's analytics, edit or QR view.
  const compareIds = useMemo(() => parseCompare(location.search), [location.search]);
  const inCompare = compareIds !== null && routeId !== null;
  /** The compared ids to keep in links from the current view. */
  const keepCompare = inCompare ? compareIds : null;

  // What the table lists; the rail lists the same. Kept while moving between
  // views, reset when the workspace changes.
  const [query, setQuery] = useState<RoutesQuery>(DEFAULT_ROUTES_QUERY);
  const [period, setPeriod] = useState<ClicksPeriod>('7d');
  const [layout, setLayout] = useState<RoutesLayout>(readLayout);
  const changeLayout = (next: RoutesLayout) => {
    setLayout(next);
    try {
      localStorage.setItem(LAYOUT_STORAGE_KEY, next);
    } catch {
      // Storage unavailable: the choice lasts for this visit only.
    }
  };
  const data = useRoutesPage(query, currentWorkspaceId, period, !analyticsPaused);

  const changeQuery = useCallback((change: Partial<RoutesQuery>) => {
    // Any change other than the page starts again from the first page.
    setQuery((q) => ({ ...q, ...change, page: change.page ?? 1 }));
  }, []);

  // Routes selected on the cards, in the order they were ticked. Kept while
  // moving between views and pages, cleared when the workspace changes.
  const [selection, setSelection] = useState<RouteDto[]>([]);
  const selectedIds = useMemo(
    () => new Set(selection.map((r) => r.id).filter((id): id is string => !!id)),
    [selection]
  );
  const toggleSelect = useCallback((route: RouteDto) => {
    if (!route.id) return;
    setSelection((sel) =>
      sel.some((r) => r.id === route.id) ? sel.filter((r) => r.id !== route.id) : [...sel, route]
    );
  }, []);
  const clearSelection = useCallback(() => setSelection([]), []);
  const compareSelection = () => {
    const ids = selection.map((r) => r.id).filter((id): id is string => !!id);
    if (ids.length >= 2) navigate(routePath(ids[0], undefined, ids));
  };

  // Full routes fetched by id when the URL points at routes that aren't on
  // the loaded page (deep link, comparison, or another page of the results).
  // Ids that could not be fetched are remembered so they aren't retried:
  // 'absent' ones are not in this workspace, others 'failed' to load.
  const [fetchedRoutes, setFetchedRoutes] = useState<Record<string, RouteDto>>({});
  const [failedIds, setFailedIds] = useState<Readonly<Record<string, 'absent' | 'failed'>>>({});
  const fetchingRef = useRef(new Set<string>());
  const fetchGenerationRef = useRef(0);
  const forgetFetched = (id: string) =>
    setFetchedRoutes((fetched) => {
      if (!(id in fetched)) return fetched;
      const { [id]: _dropped, ...rest } = fetched;
      return rest;
    });
  const markFailed = (id: string, why: 'absent' | 'failed' = 'failed') =>
    setFailedIds((failed) => ({ ...failed, [id]: why }));
  const isAbsent = routeId !== null && failedIds[routeId] === 'absent';

  // The freshest copy of a route: the loaded page, then a fetched copy, then
  // the copy kept with the selection while a fresh one is fetched.
  const findRoute = (id: string): RouteDto | null =>
    data.routes.find((r) => r.id === id) ??
    fetchedRoutes[id] ??
    selection.find((r) => r.id === id) ??
    null;

  const activeRoute: RouteDto | null = routeId ? findRoute(routeId) : null;
  const compareRoutes: RouteDto[] = inCompare
    ? (compareIds ?? NO_IDS)
        .filter((id) => !(id in failedIds))
        .map(findRoute)
        .filter((r): r is RouteDto => r !== null)
    : [];
  const selectedRoute = view === 'detail' ? activeRoute : null;
  const editingRoute = view === 'edit' ? activeRoute : null;
  const qrDesignerRoute = view === 'qr' ? activeRoute : null;

  const [domains, setDomains] = useState<DomainDto[]>([]);
  useEffect(() => {
    (async () => {
      try {
        const [userDomainsResponse, sharedDomains] = await Promise.all([
          apiService.domains.list({ page: 1, page_size: 100 }),
          apiService.domains.listShared().catch(() => [] as DomainDto[]),
        ]);
        // Shared domains first, then the user's own.
        setDomains([...sharedDomains, ...userDomainsResponse.data]);
      } catch (err) {
        console.error('Failed to fetch domains:', err);
      }
    })();
  }, []);

  // A saved route's favicon is fetched in the background: reload shortly after.
  const [iconRefreshKey, setIconRefreshKey] = useState(0);
  const iconRefreshTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const reloadRef = useRef(data.reload);
  reloadRef.current = data.reload;
  const scheduleIconRefresh = useCallback(() => {
    if (iconRefreshTimeoutRef.current) clearTimeout(iconRefreshTimeoutRef.current);
    iconRefreshTimeoutRef.current = setTimeout(() => {
      reloadRef.current().then(() => setIconRefreshKey((k) => k + 1));
      iconRefreshTimeoutRef.current = null;
    }, 2000);
  }, []);
  useEffect(() => () => {
    if (iconRefreshTimeoutRef.current) clearTimeout(iconRefreshTimeoutRef.current);
  }, []);

  // currentWorkspaceId starts as null and resolves asynchronously, so only a
  // change from one real workspace to another counts as a user switch — the
  // initial resolution must not wipe out a deep link.
  const prevWorkspaceIdRef = useRef(currentWorkspaceId);
  useEffect(() => {
    const prev = prevWorkspaceIdRef.current;
    prevWorkspaceIdRef.current = currentWorkspaceId;
    if (prev !== null && prev !== currentWorkspaceId) {
      // The route on screen may not be in the new workspace: return to the
      // list rather than leave a route that's gone on screen.
      setQuery(DEFAULT_ROUTES_QUERY);
      setSelection([]);
      fetchGenerationRef.current += 1;
      fetchingRef.current.clear();
      setFetchedRoutes({});
      setFailedIds({});
      // The message that the route isn't in the workspace asks to switch: look
      // for the route in the new one.
      if (!isAbsent) navigate('/routes');
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentWorkspaceId]);

  // Unknown /routes/* sub-paths fall back to the list.
  useEffect(() => {
    if (!parsedPath) navigate('/routes', { replace: true });
  }, [parsedPath, navigate]);

  // Fetch the shown and compared routes that aren't on the loaded page.
  const wantedKey = [routeId, ...(inCompare ? compareIds ?? NO_IDS : NO_IDS)].filter(Boolean).join(',');
  useEffect(() => {
    if (!wantedKey || !currentWorkspaceId || data.loading) return;
    const generation = fetchGenerationRef.current;
    const missing = Array.from(new Set(wantedKey.split(','))).filter(
      (id) =>
        !data.routes.some((r) => r.id === id) &&
        !(id in fetchedRoutes) &&
        !(id in failedIds) &&
        !fetchingRef.current.has(id)
    );
    missing.forEach((id) => {
      fetchingRef.current.add(id);
      apiService.routes
        .get(currentWorkspaceId, id)
        .then((route: RouteDto) => {
          if (generation !== fetchGenerationRef.current) return;
          if (route?.id) setFetchedRoutes((fetched) => ({ ...fetched, [id]: route }));
          else markFailed(id);
        })
        .catch((err) => {
          if (generation === fetchGenerationRef.current) markFailed(id, err?.response?.status === 404 ? 'absent' : 'failed');
        })
        .finally(() => {
          if (generation === fetchGenerationRef.current) fetchingRef.current.delete(id);
        });
    });
  }, [wantedKey, currentWorkspaceId, data.routes, data.loading, fetchedRoutes, failedIds]);

  // The shown route could not be loaded: back to the list.
  useEffect(() => {
    if (routeId && failedIds[routeId] === 'failed') navigate('/routes', { replace: true });
  }, [routeId, failedIds, navigate]);

  // Let a later visit to the same route try again.
  useEffect(() => {
    if (!routeId) return;
    return () =>
      setFailedIds((failed) => {
        if (!(routeId in failed)) return failed;
        const { [routeId]: _dropped, ...rest } = failed;
        return rest;
      });
  }, [routeId]);

  // Parent of the current view: edit/qr return to the route's analytics,
  // new/detail return to the list.
  const parentPath =
    (view === 'edit' || view === 'qr') && routeId ? routePath(routeId, undefined, keepCompare) : '/routes';

  useEffect(() => {
    if (view !== 'qr' && !isEditing) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        // An open navigation drawer or menu takes priority over leaving the view.
        if (document.body.classList.contains('nav-drawer-open') || isMenuOpen()) return;
        navigate(parentPath);
        e.preventDefault();
        e.stopImmediatePropagation();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [view, isEditing, parentPath, navigate]);

  useEffect(() => {
    if (isEditing || view === 'qr') return;
    const isInputFocused = () => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body) return false;
      const tag = el.tagName;
      return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
    };
    const onKey = (e: KeyboardEvent) => {
      if (isInputFocused()) return;
      if (((e.ctrlKey || e.metaKey) || e.altKey) && e.key.toLowerCase() === 'n') {
        navigate('/routes/new');
        e.preventDefault();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [isEditing, view, navigate]);

  /** The workspace to name in requests for a route: the one it is in. */
  const workspaceOf = (route: RouteDto): string => route.properties?.workspace_id || currentWorkspaceId || '';

  const handleEditRoute = (route: RouteDto) => {
    if (route.id) navigate(routePath(route.id, 'edit', keepCompare));
  };

  const handleOpenQr = (route: RouteDto) => {
    if (route.id) navigate(routePath(route.id, 'qr', keepCompare));
  };

  const handleCopyRouteUrl = async (route: RouteDto) => {
    try {
      await navigator.clipboard.writeText(shortUrl(route));
      showToast('Link copied', 'success');
    } catch (err) {
      console.error('Failed to copy URL:', err);
      showToast('Failed to copy the link', 'error');
    }
  };

  const handleDeleteRoute = async (route: RouteDto) => {
    const confirmed = await showConfirm(
      `Are you sure you want to delete the route "${route.link}"?`,
      'Delete route',
      { confirmLabel: 'Delete', variant: 'danger' }
    );
    if (!confirmed) return;
    if (!route.id) {
      showToast('Cannot delete route: missing ID', 'error');
      return;
    }
    try {
      const deletedId = route.id;
      await apiService.routes.delete(workspaceOf(route), deletedId);
      setSelection((sel) => sel.filter((r) => r.id !== deletedId));
      forgetFetched(deletedId);
      if (routeId === deletedId) {
        navigate('/routes');
      } else {
        // A deleted route drops out of the comparison.
        markFailed(deletedId);
      }
      await data.reload();
    } catch (err) {
      console.error('Failed to delete route:', err);
      showToast('Failed to delete route. Please try again.', 'error');
    }
  };

  // Routes the plan keeps active, among those loaded: what a suspended one can swap with.
  const activeRoutes = data.routes.filter((r) => r.id && !r.suspended_by_plan);

  const handleSwapRoute = async (route: RouteDto, withId: string) => {
    if (!route.id) return;
    try {
      await apiService.plans.swapRoute(workspaceOf(route), route.id, withId);
      showToast(`${route.link} will redirect again shortly. The route you chose is now suspended.`, 'success');
      await Promise.all([data.reload(), refreshEntitlements?.()]);
    } catch (err: any) {
      showToast(err.response?.data?.message || 'Failed to swap routes', 'error');
    }
  };

  // Moving a route: where it can go, and the one whose dialog is open.
  const targets = moveTargets(workspaces, currentWorkspaceId);
  const [movingRoute, setMovingRoute] = useState<RouteDto | null>(null);
  const handleMoveRoute = async (route: RouteDto, target: WorkspaceDto) => {
    const id = route.id as string;
    await apiService.routes.move(workspaceOf(route), id, target.id);
    setMovingRoute(null);
    showToast(`${route.link} is now in “${target.name}”`, 'success');
    setSelection((sel) => sel.filter((r) => r.id !== id));
    forgetFetched(id);
    await data.reload();
  };

  const actionsFor = (route: RouteDto): MenuGroup[] => {
    const groups: MenuGroup[] = [
      {
        actions: [
          { key: 'copy', label: 'Copy URL', icon: <Copy size={14} />, onSelect: () => handleCopyRouteUrl(route) },
          { key: 'qr', label: 'QR Code', icon: <QrCode size={14} />, onSelect: () => handleOpenQr(route) },
          ...(!readOnly
            ? [{ key: 'edit', label: 'Edit', icon: <Edit size={14} />, onSelect: () => handleEditRoute(route) }]
            : []),
          ...(!readOnly && route.id && targets.length > 0
            ? [{ key: 'move', label: 'Move', icon: <FolderInput size={14} />, onSelect: () => setMovingRoute(route) }]
            : []),
        ],
      },
    ];
    if (isOwner && !readOnly && route.suspended_by_plan) {
      groups.push({
        heading: `Make ${route.link} active in place of`,
        actions: activeRoutes.map((r) => ({
          key: `swap-${r.id}`,
          label: r.link,
          onSelect: () => handleSwapRoute(route, r.id as string),
        })),
      });
    }
    if (!readOnly) {
      groups.push({
        actions: [
          { key: 'delete', label: 'Delete', icon: <Trash2 size={14} />, danger: true, onSelect: () => handleDeleteRoute(route) },
        ],
      });
    }
    return groups;
  };

  const createControl = readOnly ? null : (
    <button
      className="btn btn-primary btn-sm rp-create-btn"
      onClick={() => navigate('/routes/new')}
      disabled={routeLimit.locked}
      title={routeLimit.locked ? "The Owner's plan allows no more routes" : undefined}
    >
      <Plus size={16} />
      New route
      {routeLimit.locked && <LockMark entitlement="routes" />}
    </button>
  );

  const notice = readOnly ? (
    <SuspendedWorkspaceHint />
  ) : routeLimit.locked ? (
    <UpgradeHint
      entitlement="routes"
      message={`The Owner's plan allows ${routeLimit.value ?? 0} route${routeLimit.value === 1 ? '' : 's'}, and ${routeLimit.used ?? 0} are in use.`}
    />
  ) : null;

  if (!currentWorkspaceId && workspacesLoading === false) {
    return (
      <div className="routes-page container">
        <LoadError title="Error Loading Routes" message="Your workspaces could not be loaded." onRetry={refreshWorkspaces} />
      </div>
    );
  }

  if (!hasDetail) {
    return (
      <div className="routes-page container">
        {movingRoute && (
          <MoveRouteDialog
            route={movingRoute}
            targets={targets}
            onMove={(target) => handleMoveRoute(movingRoute, target)}
            onClose={() => setMovingRoute(null)}
          />
        )}
        <RoutesList
          routes={data.routes}
          totalCount={data.totalCount}
          loading={data.loading}
          error={data.error}
          onRetry={data.reload}
          query={query}
          onQueryChange={changeQuery}
          period={period}
          onPeriodChange={setPeriod}
          clicks={data.clicks}
          iconRefreshKey={iconRefreshKey}
          routeHref={routeHref}
          onOpen={(route) => route.id && navigate(routePath(route.id))}
          actionsFor={actionsFor}
          createControl={createControl}
          notice={notice && <div className="rp-notice">{notice}</div>}
          layout={layout}
          onLayoutChange={changeLayout}
          selectedIds={selectedIds}
          onToggleSelect={toggleSelect}
          onClearSelection={clearSelection}
          onCompare={compareSelection}
        />
      </div>
    );
  }

  const inert = isEditing || view === 'qr';

  return (
    <div className={`routes-page has-detail${inCompare ? ' with-rail' : ''}${inert ? ' editing' : ''}`}>
      <div className="rp-panes">
        {inCompare && (
          <RoutesRail
            routes={compareRoutes}
            currentId={routeId}
            routeHref={(route) => (route.id ? routePath(route.id, undefined, compareIds) : '/routes')}
            onBack={() => navigate('/routes')}
            inert={inert}
            iconRefreshKey={iconRefreshKey}
          />
        )}

        <div className="rp-detail">
          <div className="rs-mobile-back">
            <button
              type="button"
              className="btn btn-outline btn-sm"
              onClick={() => navigate('/routes')}
            >
              <ChevronLeft size={16} />
              Routes
            </button>
          </div>
          {readOnly && <div className="rp-detail-notice"><SuspendedWorkspaceHint /></div>}
          {isAbsent ? (
            <div className="rp-absent">
              <h1 className="page-title">This route isn&apos;t in {workspaceName ? `“${workspaceName}”` : 'this workspace'}</h1>
              <p>It may be in another workspace. If so, switch to that one at the top. Otherwise it has been deleted.</p>
              <button type="button" className="btn btn-outline" onClick={() => navigate('/routes')}>
                Back to routes
              </button>
            </div>
          ) : routeId && !activeRoute ? (
            <LoadingSpinner />
          ) : qrDesignerRoute ? (() => {
            const qrUrl = qrDesignerRoute.domain?.name ? shortUrl(qrDesignerRoute) : '';
            return (
              <div className="rp-form wide">
                <div className="page-title-section">
                  <h1 className="page-title">QR Code</h1>
                  {qrUrl && <p className="page-subtitle address">{qrUrl}</p>}
                </div>
                {qrUrl ? (
                  <QRCodeDesigner
                    key={qrDesignerRoute.id}
                    url={qrUrl}
                    routeId={qrDesignerRoute.id}
                    workspaceId={workspaceOf(qrDesignerRoute)}
                    ownerId={qrDesignerRoute.properties?.owner_id}
                    onCancel={() => navigate(parentPath)}
                  />
                ) : (
                  <p className="ledger-section ledger-empty">
                    This route has no domain. Assign a domain to generate a QR code URL.
                  </p>
                )}
              </div>
            );
          })() : isEditing ? (
            <div className="rp-form">
              <RouteForm
                route={editingRoute}
                domains={domains}
                workspaces={workspaces}
                showWorkspace
                onSave={async (formData, workspaceId) => {
                  let savedId: string | undefined;
                  if (editingRoute?.id) {
                    await apiService.routes.update(workspaceId, editingRoute.id, formData);
                    savedId = editingRoute.id;
                  } else {
                    const created = await apiService.routes.create(workspaceId, formData as CreateRouteDto);
                    if (workspaceId !== currentWorkspaceId) {
                      // It can't be shown here: say where it is.
                      const name = workspaces.find((w) => w.id === workspaceId)?.name;
                      showToast(`${created?.link ?? 'The route'} was created in “${name}”`, 'success');
                      navigate('/routes');
                      return;
                    }
                    savedId = created?.id;
                  }
                  // Fetch the saved route again unless the reloaded page has it.
                  if (savedId) forgetFetched(savedId);
                  await data.reload();
                  navigate(savedId ? routePath(savedId, undefined, keepCompare) : '/routes');
                  scheduleIconRefresh();
                }}
                onCancel={() => navigate(parentPath)}
              />
            </div>
          ) : selectedRoute ? (
            <RouteDetail
              route={selectedRoute}
              readOnly={readOnly}
              workspaceId={workspaceOf(selectedRoute)}
              workspaces={workspaces}
              analyticsPaused={analyticsPaused}
              onEdit={handleEditRoute}
              onQr={handleOpenQr}
            />
          ) : null}
        </div>
      </div>
    </div>
  );
};

export default RoutesPage;
