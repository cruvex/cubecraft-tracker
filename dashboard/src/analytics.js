// Page views and events for Umami, without cookies. Only the player-open event holds a player name.
const SCRIPT_URL = "https://pulse.cubecraftplus.net/pulse.js";
const WEBSITE_ID = "6cd55f5b-3638-4b47-b7d2-ff62ee915c59";
const SITE_HOST = "cubecraftplus.net";

let loaded = null;
let lastPath = null;

// Added from here, not index.html, so a slow or blocked Umami never holds up the page.
function loadScript() {
  return new Promise((resolve) => {
    const script = document.createElement("script");
    script.src = SCRIPT_URL;
    script.dataset.websiteId = WEBSITE_ID;
    // Umami misses Navigation API navigations, so views are sent by hand.
    script.dataset.autoTrack = "false";
    script.onload = resolve;
    document.head.append(script);
  });
}

function withoutPlayer(url) {
  return url.replace(/\/player\/.*/, "/player");
}

function send(fields) {
  if (window.location.hostname !== SITE_HOST) return;
  loaded ??= loadScript();

  const url = withoutPlayer(window.location.pathname);
  loaded.then(() =>
    window.umami?.track((props) => ({
      ...props,
      url,
      // The title can hold a player name.
      title: undefined,
      referrer: "",
      ...fields(props),
    })),
  );
}

/** Record the current path as a page view, once per path change. */
export function trackView() {
  const path = window.location.pathname;
  if (path === lastPath) return;

  const isFirst = lastPath === null;
  lastPath = path;
  send((props) => (isFirst ? { referrer: withoutPlayer(props.referrer) } : {}));
}

/** Record something the visitor did, e.g. `trackEvent("period-change", { chart: "leaderboard", period: "7d" })`. */
export function trackEvent(name, data) {
  send(() => ({ name, data }));
}

const reportedErrors = new Set();

/** Record a failed API request, once per page load so a polled endpoint does not flood the stats. */
export function trackLoadError(path, status) {
  const endpoint = withoutPlayer(path.split("?")[0]);
  const key = `${endpoint} ${status}`;
  if (reportedErrors.has(key)) return;

  reportedErrors.add(key);
  trackEvent("load-error", { endpoint, status: String(status) });
}
