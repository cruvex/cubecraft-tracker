// Page views for Umami, without cookies or player names.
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

/** Record the current path as a page view, once per path change. */
export function trackView() {
  const path = window.location.pathname;
  if (window.location.hostname !== SITE_HOST || path === lastPath) return;

  const isFirst = lastPath === null;
  lastPath = path;
  loaded ??= loadScript();

  loaded.then(() =>
    window.umami?.track((props) => ({
      ...props,
      url: withoutPlayer(path),
      // The title can hold a player name.
      title: undefined,
      referrer: isFirst ? withoutPlayer(props.referrer) : "",
    })),
  );
}
