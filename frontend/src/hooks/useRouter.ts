import { useCallback, useEffect, useMemo, useState } from "react";
import { parseRoute, type ParsedRoute } from "../routing/routes";

interface LocationState {
  pathname: string;
  search: string;
}

function readLocation(): LocationState {
  return {
    pathname: window.location.pathname,
    search: window.location.search
  };
}

export function useRouter() {
  const [location, setLocation] = useState<LocationState>(readLocation);

  useEffect(() => {
    const onPopState = () => {
      setLocation(readLocation());
    };
    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  const navigate = useCallback((to: string, options?: { replace?: boolean }) => {
    const current = `${window.location.pathname}${window.location.search}`;
    if (current !== to) {
      if (options?.replace) {
        window.history.replaceState({}, "", to);
      } else {
        window.history.pushState({}, "", to);
      }
    }
    setLocation(readLocation());
  }, []);

  const route: ParsedRoute = useMemo(
    () => parseRoute(location.pathname),
    [location.pathname]
  );

  return {
    pathname: location.pathname,
    search: location.search,
    route,
    navigate
  };
}
