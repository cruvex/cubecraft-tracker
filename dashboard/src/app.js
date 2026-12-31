// Entry point: bootstraps the dashboard and wires the top-level controls; feature logic lives in the imports.
import { state, notify } from "./state.js";
import { trackEvent } from "./analytics.js";
import { Chart } from "./charts/register.js";
import { el } from "./dom.js";
import { apiFetch, endpoints } from "./api.js";
import { startRouter, updatePath, setTitle } from "./router.js";
import { updateLeaderboardDescription } from "./labels.js";
import { loadPlayerProfile } from "./playerProfile.js";
import { updatePlayerChartTheme } from "./charts/playerChart.js";
import { updateLeaderboardChartTheme } from "./charts/leaderboardChart.js";
import { updatePopulationChartTheme } from "./charts/populationChart.js";
import {
  loadServerPopulation,
  updateServerPopulationChartTheme,
} from "./charts/serverPopulationChart.js";
import { loadActiveHours, updateActiveHoursChartTheme } from "./charts/activeHoursChart.js";
import { startServerStatus, stopServerStatus } from "./serverStatus.js";
import {
  loadComparisonChart,
  renderComparisonChart,
  updateComparisonChartTheme,
} from "./charts/comparisonChart.js";
import { setupSearch } from "./search.js";
import { setupComparisonSelection } from "./comparisonSelection.js";
import { loadComparisonState, saveComparisonState } from "./comparisonStore.js";

// Side-effect imports: they export nothing and look removable, but dropping them drops the modules.
import "./topGainers.js";
import "./gameNotices.js";
import "./elements/theme-toggle.js";

// Each view is set up on first show and then left alone; switching back restores rather than rebuilds.
let gameViewReady = false;
let serverViewReady = false;

async function renderRoute(route) {
  if (route.redirect) {
    window.location.href = "/";
    return;
  }
  if (route.view === "server") showServerView();
  else if (route.view === "privacy") showPrivacyView();
  else await showGameView(route);
}

function showView(view) {
  el("gameView").hidden = view !== "game";
  el("serverView").hidden = view !== "server";
  el("privacyView").hidden = view !== "privacy";
  // Only the game view has a game to pick.
  el("gameSelector").hidden = view !== "game";
  setActiveTab(view);
}

function setActiveTab(view) {
  el("viewTabs")
    .querySelectorAll(".nav-tab")
    .forEach((tab) => tab.classList.toggle("active", tab.dataset.view === view));
}

/** A canvas hidden during a window resize never got the callback, so it draws stale until nudged. */
function resizeCharts(container) {
  container.querySelectorAll("canvas").forEach((canvas) => Chart.getChart(canvas)?.resize());
}

function showPrivacyView() {
  stopServerStatus();
  showView("privacy");
  setTitle("privacy");
}

function showServerView() {
  showView("server");

  if (!serverViewReady) {
    serverViewReady = true;
    el("serverRangeToggle").onclick = (e) => {
      const btn = e.target.closest(".toggle-btn");
      if (!btn || btn.classList.contains("active")) return;

      el("serverRangeToggle")
        .querySelectorAll(".toggle-btn")
        .forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      state.serverHours = Number(btn.dataset.hours);
      trackEvent("period-change", { chart: "server-population", period: `${state.serverHours}h` });

      notify("serverHours");
    };
  }

  resizeCharts(el("serverView"));
  setTitle("server");

  // Refetched on every visit: a minute-resolution series goes stale fast.
  loadServerPopulation();
  loadActiveHours();
  startServerStatus();
}

async function showGameView(route) {
  stopServerStatus();
  showView("game");

  if (!gameViewReady) {
    gameViewReady = true;
    await bootstrapGameView(route);
    return;
  }

  resizeCharts(el("gameView"));

  // Returning from /server: charts and state survived, so only the address bar needs putting back.
  updatePath();
  if (route.playerIgn) loadPlayerProfile(route.playerIgn);
}

/** How the visitor got to a player in the address bar, so refreshing is not counted as following a link. */
function pageLoadSource() {
  const [load] = performance.getEntriesByType("navigation");
  return load?.type === "reload" ? "reload" : "link";
}

async function bootstrapGameView({ gameName: initialGameName, playerIgn: initialPlayerIgn }) {
  // Restore the persisted comparison view before any chart loads.
  loadComparisonState();

  try {
    state.games = await apiFetch(endpoints.games());

    // Default to Team Eggwars if no game found in path
    if (!initialGameName) {
      state.currentGame = state.games.find((g) => g.name === "team_eggwars") || state.games[0];
    } else {
      const game = state.games.find((g) => g.name === initialGameName);
      if (!game) {
        window.location.href = "/";
        return;
      }
      state.currentGame = game;
    }

    const selector = el("gameSelector");
    const inactiveGroup = document.createElement("optgroup");
    inactiveGroup.label = "Inactive";
    state.games.forEach((game) => {
      const opt = document.createElement("option");
      opt.value = game.id;
      opt.textContent = game.displayName;
      opt.selected = game.id === state.currentGame?.id;
      (game.active ? selector : inactiveGroup).appendChild(opt);
    });
    if (inactiveGroup.children.length) selector.appendChild(inactiveGroup);

    selector.onchange = (e) => {
      const gameId = Number(e.target.value);
      state.currentGame = state.games.find((g) => g.id === gameId) || null;
      if (state.currentPlayer) state.currentPlayer.data = null;
      updateLeaderboardDescription();
      updatePath();
      notify("game");
    };

    // Its own timeframe: 24H, 7D or 30D.
    el("populationRangeToggle").onclick = (e) => {
      const btn = e.target.closest(".toggle-btn");
      if (!btn || btn.classList.contains("active")) return;

      el("populationRangeToggle")
        .querySelectorAll(".toggle-btn")
        .forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      state.populationHours = Number(btn.dataset.hours);
      trackEvent("period-change", { chart: "game-population", period: `${state.populationHours}h` });

      notify("populationHours");
    };

    el("leaderboardDaysToggle").onclick = (e) => {
      const btn = e.target.closest(".toggle-btn");
      if (!btn || btn.classList.contains("active")) return;

      el("leaderboardDaysToggle")
        .querySelectorAll(".toggle-btn")
        .forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      state.leaderboardDays = Number(btn.dataset.days);
      trackEvent("period-change", { chart: "leaderboard", period: `${state.leaderboardDays}d` });

      updateLeaderboardDescription();
      notify("leaderboardDays");
    };

    // Comparison controls (independent timeframe + total/gained), synced to the restored state first.
    el("comparisonTimeframe").value = String(state.comparisonDays);
    el("comparisonModeToggle")
      .querySelectorAll(".toggle-btn")
      .forEach((b) => b.classList.toggle("active", b.dataset.mode === state.comparisonMode));

    el("comparisonTimeframe").onchange = (e) => {
      state.comparisonDays = Number(e.target.value);
      trackEvent("period-change", { chart: "comparison", period: `${state.comparisonDays}d` });
      saveComparisonState();
      loadComparisonChart(state.comparisonPlayers);
    };

    el("comparisonModeToggle").onclick = (e) => {
      const btn = e.target.closest(".toggle-btn");
      if (!btn || btn.classList.contains("active")) return;
      el("comparisonModeToggle")
        .querySelectorAll(".toggle-btn")
        .forEach((b) => b.classList.remove("active"));
      btn.classList.add("active");
      state.comparisonMode = btn.dataset.mode;
      saveComparisonState();
      // Pure re-render of cached data, no refetch needed.
      renderComparisonChart(state.comparisonData);
    };

    updateLeaderboardDescription();

    // Same fan-out as a game change, so the initial load never drifts from it.
    await Promise.all([
      notify("game"),
      initialPlayerIgn ? loadPlayerProfile(initialPlayerIgn, { source: pageLoadSource() }) : Promise.resolve(),
    ]);
    if (!initialPlayerIgn) {
      updatePath();
    }
    // A player that failed to load never reached updatePath, so the game still names the tab.
    setTitle("game");
  } catch (err) {
    console.error("Initialization failed", err);
  }

  setupSearch();
  setupComparisonSelection();
  document.querySelector(".discord-link").addEventListener("click", () => trackEvent("discord-click"));

  el("displayModeToggle").onclick = (e) => {
    const btn = e.target.closest(".toggle-btn");
    if (!btn || btn.classList.contains("active")) return;

    el("displayModeToggle")
      .querySelectorAll(".toggle-btn")
      .forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
    state.displayMode = btn.dataset.mode;
    notify("displayMode");

    if (state.currentPlayer && state.currentPlayer.data) {
      loadPlayerProfile(state.currentPlayer.ign);
    }
  };

}

function init() {
  // Re-theme every chart on theme change; each updater no-ops when its chart does not exist.
  new MutationObserver((mutations) => {
    mutations.forEach((mutation) => {
      if (mutation.attributeName === "theme") {
        updatePlayerChartTheme();
        updateLeaderboardChartTheme();
        updateComparisonChartTheme();
        updatePopulationChartTheme();
        updateServerPopulationChartTheme();
        updateActiveHoursChartTheme();
      }
    });
  }).observe(document.documentElement, { attributes: true });

  startRouter(renderRoute);
}

init();
