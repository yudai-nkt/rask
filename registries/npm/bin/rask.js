#!/usr/bin/env node
// Runs the rask binary from the optional dependency for this platform.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const pkg = `@yudai-nkt/rask-cli-${process.platform}-${process.arch}`;
let bin;
try {
  bin = fileURLToPath(import.meta.resolve(`${pkg}/bin/rask`));
} catch {
  console.error(`rask: no prebuilt binary for ${process.platform}-${process.arch} (${pkg} is not installed)`);
  process.exit(1);
}

const result = spawnSync(bin, process.argv.slice(2), { stdio: "inherit" });
if (result.error) throw result.error;
if (result.signal) process.kill(process.pid, result.signal);
process.exit(result.status);
