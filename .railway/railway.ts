import { defineRailway, github, image, postgres, preserve, project, service, volume } from "railway/iac";

const REPO = "cruvex/cubecraft-tracker";
const REGION = "europe-west4-drams3a";
const API_PORT = 8080;

export default defineRailway((ctx) => {
  const isProd = ctx.environment === "production";

  const source = github(REPO, { branch: "main", rootDirectory: "/" });

  const db = postgres("Postgres", { region: REGION });
  // The TCP proxy is how anything outside Railway reaches the database.
  db.networking = {
    privateNetworkEndpoint: "postgres",
    tcpProxies: { "5432": {} },
  };

  const dbVolume = volume("postgres-volume", {
    allowOnlineResize: true,
    region: REGION,
    sizeMB: 5000,
  });

  const scraperVolume = volume("scraper-volume", {
    allowOnlineResize: true,
    region: REGION,
    sizeMB: 5000,
  });

  const api = service("api", {
    source,
    build: {
      builder: "DOCKERFILE",
      dockerfilePath: "/api/Dockerfile",
      watchPatterns: ["/api/**"],
    },
    healthcheck: "/api/healthz",
    env: {
      DATABASE__URL: db.env.DATABASE_URL,
    },
  });

  // Written out as a reference because api.env.RAILWAY_PRIVATE_DOMAIN is an object, not a string.
  const apiUrl = "${{" + api.name + ".RAILWAY_PRIVATE_DOMAIN}}:" + API_PORT;

  const scraper = service("scraper", {
    source,
    build: {
      builder: "DOCKERFILE",
      dockerfilePath: "/scraper/Dockerfile",
      watchPatterns: ["/scraper/**"],
    },
    healthcheck: "/healthz",
    // Holds the Microsoft sign-in, so a redeploy does not need a new one.
    volumeMounts: { "/data/auth": scraperVolume },
    env: {
      DATABASE_URL: db.env.DATABASE_URL,
      CUBEPANION_API_KEY: preserve(),
      CUBEPANION_SUBMITTER_UUID: preserve(),
      DISCORD_WEBHOOK_URL: preserve(),
      MC_AUTH_DIR: preserve(),
      MC_USERNAME: preserve(),
      RAILWAY_RUN_UID: preserve()
    },
  });

  const dashboard = service("dashboard", {
    source,
    build: {
      builder: "DOCKERFILE",
      dockerfilePath: "/caddy/Dockerfile",
      watchPatterns: ["/caddy/**", "/dashboard/**"],
    },
    // Domains are globally unique, so another environment would take it off production.
    domains: isProd ? [{ domain: "cubecraftplus.net", port: 80 }] : undefined,
    env: {
      BACKEND_URL: apiUrl,
    },
  });

  const bot = service("bot", {
    source,
    build: {
      builder: "DOCKERFILE",
      dockerfilePath: "/bot/Dockerfile",
      watchPatterns: ["/bot/**"],
    },
    env: {
      API_URL: apiUrl,
      DISCORD_TOKEN: preserve(),
      UMAMI_URL: "http://${{umami.RAILWAY_PRIVATE_DOMAIN}}:3000",
      // The "Discord bot" website in Umami. Without it nothing is tracked.
      UMAMI_WEBSITE_ID: preserve(),
    },
  });

  // Page views for the dashboard. Its tables are in their own database on the same server, with their own login.
  const umami = service("umami", {
    source: image("ghcr.io/umami-software/umami:3.5.1"),
    healthcheck: "/api/heartbeat",
    domains: isProd ? [{ domain: "pulse.cubecraftplus.net", port: 3000 }] : undefined,
    env: {
      APP_SECRET: preserve(),
      DB_PASSWORD: preserve(),
      DATABASE_URL: "postgresql://umami:${{DB_PASSWORD}}@${{" + db.name + ".RAILWAY_PRIVATE_DOMAIN}}:5432/umami",
      // Railway sets its own otherwise, and the domain points here.
      PORT: "3000",
      // Ad blockers know the default names; dashboard/src/analytics.js loads this one.
      TRACKER_SCRIPT_NAME: "pulse.js",
      COLLECT_API_ENDPOINT: "/api/pulse",
      DISABLE_TELEMETRY: "1",
    },
  });

  return project("CubeCraft+", {
    resources: [db, dbVolume, scraperVolume, api, scraper, dashboard, bot, umami],
  });
});
