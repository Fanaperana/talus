import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from 'react';

export type Route = { page: 'entries'; tag?: string; imported?: boolean } | { page: 'generator' } | { page: 'agents' } | { page: 'activity' } | { page: 'settings' };

interface AppCtx {
  route: Route;
  go(r: Route): void;
  /** Bumped after any change; views refetch on it. */
  version: number;
  refresh(): void;
}

const Ctx = createContext<AppCtx | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const [route, go] = useState<Route>({ page: 'entries' });
  const [version, setVersion] = useState(0);
  const refresh = useCallback(() => setVersion((v) => v + 1), []);
  const value = useMemo(() => ({ route, go, version, refresh }), [route, version, refresh]);
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useApp() {
  const c = useContext(Ctx);
  if (!c) throw new Error('useApp outside AppProvider');
  return c;
}

export function routeKey(r: Route) {
  return r.page === 'entries' ? `entries:${r.tag ?? ''}:${r.imported ? 'imported' : ''}` : r.page;
}
