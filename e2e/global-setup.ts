import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { startServers } from "./helpers/servers";

const root = fileURLToPath(new URL("..", import.meta.url));
const here = fileURLToPath(new URL(".", import.meta.url));

/**
 * Builds the encrypted e2e book "Household" several times, as Household.kuducash, Accounts.kuducash,
 * Register.kuducash, History.kuducash, Reconcile.kuducash, Protection.kuducash and Import.kuducash
 * (crates/kuducash-devtools, make-e2e-book), then starts
 * the gallery preview and kuducash-server. The returned function is Playwright's teardown.
 */
export default async function globalSetup(): Promise<() => Promise<void>> {
  // Books created by earlier runs (setup flow, protection journey) would change file names
  // and the start screen's list; only the generated book stays.
  const books = join(here, ".books");
  if (existsSync(books)) {
    for (const name of readdirSync(books)) {
      if (name !== "Household.kuducash")
        rmSync(join(books, name), { recursive: true, force: true });
    }
  }
  // Household for most tests; the others are the same book under other file names, for the
  // journeys whose changes would otherwise show elsewhere. Creating those books through the
  // API would count against the unlock rate limit (FEAT-BOOK-CREATE 6).
  for (const file of [
    "Household.kuducash",
    "Accounts.kuducash",
    "Register.kuducash",
    "History.kuducash",
    "Reconcile.kuducash",
    "Protection.kuducash",
    "Import.kuducash",
  ])
    execFileSync(
      "cargo",
      [
        "run",
        "-q",
        "-p",
        "kuducash-devtools",
        "--bin",
        "make-e2e-book",
        "--",
        `e2e/.books/${file}`,
        "--passphrase",
        "e2e-passphrase-1",
      ],
      { cwd: root, stdio: "inherit" },
    );
  return await startServers(
    [
      {
        name: "gallery",
        command: "pnpm",
        args: ["-C", "../ui", "preview:gallery", "--host", "127.0.0.1"],
        cwd: here,
        url: "http://127.0.0.1:4174/_design",
        timeoutMs: 60_000,
      },
      {
        // Serves ../ui/dist and the API; the first run compiles the server.
        name: "kuducash-server",
        command: "cargo",
        args: [
          "run",
          "-q",
          "-p",
          "kuducash-server",
          "--",
          "--config",
          "kuducash-e2e.toml",
        ],
        cwd: here,
        url: "http://127.0.0.1:7343/",
        timeoutMs: 600_000,
      },
    ],
    `${here}.logs`,
  );
}
