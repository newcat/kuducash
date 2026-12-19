import { spawn, type ChildProcess } from "node:child_process";
import { mkdirSync, openSync } from "node:fs";
import { join } from "node:path";

/**
 * Starts the servers the tests need, instead of Playwright's `webServer`.
 *
 * Playwright first checks whether a server already runs by connecting to its port. On some
 * machines (WSL in mirrored networking mode) a connection to a closed localhost port isn't
 * refused but dropped, so that check waits for the full TCP timeout (over 2 minutes) per
 * server. Here every probe gives up after a second.
 */
export interface ServerSpec {
  name: string;
  command: string;
  args: string[];
  cwd: string;
  /** Answers 2xx once the server is ready. */
  url: string;
  timeoutMs: number;
}

const PROBE_MS = 1000;
const POLL_MS = 250;

async function answers(url: string): Promise<boolean> {
  try {
    const response = await fetch(url, {
      signal: AbortSignal.timeout(PROBE_MS),
    });
    return response.ok;
  } catch {
    return false;
  }
}

const elapsed = (since: number) =>
  `${((Date.now() - since) / 1000).toFixed(1)} s`;

/**
 * Starts each server, waits until all answer, and returns the function that stops them.
 * A server already answering at its URL is an error: every run starts from a clean state. Output goes to `<logDir>/<name>.log`.
 */
export async function startServers(
  specs: ServerSpec[],
  logDir: string,
): Promise<() => Promise<void>> {
  mkdirSync(logDir, { recursive: true });
  const started: { spec: ServerSpec; child: ChildProcess }[] = [];
  const stop = async () => {
    for (const { child } of started) {
      // Each server runs in its own process group: cargo and pnpm start children of their own.
      if (child.pid !== undefined && child.exitCode === null) {
        try {
          process.kill(-child.pid, "SIGTERM");
        } catch {
          // Already gone.
        }
      }
    }
    await Promise.all(
      started.map(
        ({ child }) =>
          new Promise<void>((resolve) => {
            if (child.exitCode !== null) resolve();
            else child.once("exit", () => resolve());
          }),
      ),
    );
  };

  try {
    await Promise.all(
      specs.map(async (spec) => {
        const since = Date.now();
        // A server left running would carry its sessions, limits and books into this run.
        if (await answers(spec.url))
          throw new Error(
            `${spec.name}: ${spec.url} is already in use; stop that server first`,
          );
        const log = join(logDir, `${spec.name}.log`);
        console.log(`[servers] ${spec.name}: starting (log: ${log})`);
        const fd = openSync(log, "w");
        const child = spawn(spec.command, spec.args, {
          cwd: spec.cwd,
          stdio: ["ignore", fd, fd],
          detached: true,
        });
        started.push({ spec, child });
        const exited = new Promise<never>((_, reject) => {
          child.once("exit", (code) => {
            reject(
              new Error(
                `${spec.name} exited with code ${String(code)} before it was ready; see ${log}`,
              ),
            );
          });
        });
        const ready = (async () => {
          while (Date.now() - since < spec.timeoutMs) {
            if (await answers(spec.url)) return;
            await new Promise((r) => setTimeout(r, POLL_MS));
          }
          throw new Error(
            `${spec.name} didn't answer at ${spec.url} within ${String(spec.timeoutMs / 1000)} s; see ${log}`,
          );
        })();
        await Promise.race([ready, exited]);
        console.log(`[servers] ${spec.name}: ready after ${elapsed(since)}`);
      }),
    );
  } catch (e) {
    await stop();
    throw e;
  }
  return stop;
}
