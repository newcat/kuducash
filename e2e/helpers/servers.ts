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

/** Whether the URL answers 2xx: the server is ready. */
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

/** Whether anything answers at the URL at all, with any status: the port is taken. */
async function responds(url: string): Promise<boolean> {
  try {
    await fetch(url, { signal: AbortSignal.timeout(PROBE_MS) });
    return true;
  } catch {
    return false;
  }
}

const elapsed = (since: number) =>
  `${((Date.now() - since) / 1000).toFixed(1)} s`;

const STOP_GRACE_MS = 10_000;

/** Sends a signal to the child's process group: cargo and pnpm start children of their own. */
function signal(child: ChildProcess, name: NodeJS.Signals): void {
  if (child.pid === undefined) return;
  try {
    process.kill(-child.pid, name);
  } catch {
    // Already gone.
  }
}

const done = (child: ChildProcess) =>
  child.exitCode !== null || child.signalCode !== null;

/** Stops each child with SIGTERM, and with SIGKILL if it is still there after the grace time. */
async function stopAll(children: ChildProcess[]): Promise<void> {
  await Promise.all(
    children.map(
      (child) =>
        new Promise<void>((resolve) => {
          if (done(child)) {
            resolve();
            return;
          }
          const kill = setTimeout(() => {
            signal(child, "SIGKILL");
          }, STOP_GRACE_MS);
          child.once("exit", () => {
            clearTimeout(kill);
            resolve();
          });
          signal(child, "SIGTERM");
        }),
    ),
  );
}

/**
 * Starts each server, waits until all answer, and returns the function that stops them.
 * Output goes to `<logDir>/<name>.log`.
 *
 * Anything already answering at a server's URL, with any status, is an error, checked for
 * every server before `prepare` runs and before anything starts: every run starts from a
 * clean state, and a second run must not touch the files of one still going.
 */
export async function startServers(
  specs: ServerSpec[],
  logDir: string,
  prepare: () => void = () => undefined,
): Promise<() => Promise<void>> {
  // A server left running would carry its sessions, limits and books into this run.
  const taken = await Promise.all(specs.map((spec) => responds(spec.url)));
  const busy = specs.filter((_, i) => taken[i]);
  if (busy.length > 0)
    throw new Error(
      busy
        .map(
          (s) =>
            `${s.name}: ${s.url} is already in use; stop that server first`,
        )
        .join("\n"),
    );
  prepare();
  mkdirSync(logDir, { recursive: true });

  // Every child exists before any wait, so a failure stops all of them.
  const since = Date.now();
  const started = specs.map((spec) => {
    const log = join(logDir, `${spec.name}.log`);
    console.log(`[servers] ${spec.name}: starting (log: ${log})`);
    const fd = openSync(log, "w");
    const child = spawn(spec.command, spec.args, {
      cwd: spec.cwd,
      stdio: ["ignore", fd, fd],
      detached: true,
    });
    return { spec, child, log };
  });
  const stop = () => stopAll(started.map((s) => s.child));

  const results = await Promise.allSettled(
    started.map(async ({ spec, child, log }) => {
      const exited = new Promise<never>((_, reject) => {
        child.once("exit", (code, sig) => {
          reject(
            new Error(
              `${spec.name} exited with ${sig ?? `code ${String(code)}`} before it was ready; see ${log}`,
            ),
          );
        });
      });
      const ready = (async () => {
        while (Date.now() - since < spec.timeoutMs) {
          // `exited` has already failed this server; only end the polling.
          if (done(child)) return;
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
  const failed = results.find((r) => r.status === "rejected");
  if (failed) {
    await stop();
    throw failed.reason;
  }
  return stop;
}
