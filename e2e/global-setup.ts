import { mkdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { startServers } from "./helpers/servers";

const here = fileURLToPath(new URL(".", import.meta.url));

/**
 * Starts the gallery preview and kuducash-server on an empty books folder: the journey
 * creates its own book, and nothing is left from an earlier run. The returned function is
 * Playwright's teardown.
 */
export default async function globalSetup(): Promise<() => Promise<void>> {
  const books = join(here, ".books");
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
    // Only once no server answers: a run still going keeps its books.
    () => {
      rmSync(books, { recursive: true, force: true });
      mkdirSync(books);
    },
  );
}
