export interface ApiEndpoint {
  url: string;
  isDefault: boolean;
}

function host(value: string): string {
  return new URL(value).hostname.replace(/^www\./, "");
}

function isHomepage(endpoint: URL, site: URL): boolean {
  return (
    endpoint.origin === site.origin &&
    endpoint.pathname.replace(/\/+$/, "") === site.pathname.replace(/\/+$/, "")
  );
}

export function parsePublishedApiEndpoints(
  value: unknown,
  siteUrl: string,
  apiUrl: string,
): ApiEndpoint[] {
  try {
    const items = typeof value === "string" ? JSON.parse(value) : value;
    if (!Array.isArray(items)) return [];
    const site = new URL(siteUrl);
    const siteHost = host(siteUrl);
    const apiHost = host(apiUrl);
    const endpoints: {
      url: string;
      isHomepage: boolean;
      isPublishedDefault: boolean;
    }[] = [];

    for (const item of items) {
      const raw = typeof item === "string" ? item : item?.url;
      if (typeof raw !== "string") continue;
      let url: URL;
      try {
        url = new URL(raw.trim());
      } catch {
        continue;
      }
      if (
        !["http:", "https:"].includes(url.protocol) ||
        url.username ||
        url.password ||
        url.search ||
        url.hash ||
        (url.hostname.replace(/^www\./, "") === siteHost &&
          url.hostname.replace(/^www\./, "") !== apiHost)
      )
        continue;

      const normalized = url.href.replace(/\/+$/, "");
      if (!endpoints.some((endpoint) => endpoint.url === normalized)) {
        endpoints.push({
          url: normalized,
          isHomepage: isHomepage(url, site),
          isPublishedDefault:
            typeof item === "object" && item !== null && item.is_default === true,
        });
      }
      if (endpoints.length === 2) break;
    }

    const hasGateway = endpoints.some((endpoint) => !endpoint.isHomepage);
    const preferredIndex = endpoints.findIndex(
      (endpoint) =>
        (!hasGateway || !endpoint.isHomepage) && endpoint.isPublishedDefault,
    );
    const primaryIndex =
      preferredIndex >= 0
        ? preferredIndex
        : endpoints.findIndex((endpoint) => !hasGateway || !endpoint.isHomepage);

    return endpoints
      .map(({ url }, index) => ({ url, isDefault: index === primaryIndex }))
      .sort((a, b) => Number(b.isDefault) - Number(a.isDefault));
  } catch {
    return [];
  }
}
