import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const frontendDir = resolve(dirname(fileURLToPath(import.meta.url)), "..");

export function readAppVersion() {
  const pkgPath = resolve(frontendDir, "package.json");
  const pkg = JSON.parse(readFileSync(pkgPath, "utf8"));
  return pkg.version || "0.0.0";
}

export function computeBuildId() {
  const version = readAppVersion();

  const hash = createHash("sha256");
  for (const rel of ["public/wasm/sim_wasm.js", "public/wasm/sim_wasm_bg.wasm"]) {
    const filePath = resolve(frontendDir, rel);
    if (existsSync(filePath)) {
      hash.update(readFileSync(filePath));
    }
  }
  const wasmDigest = hash.digest("hex").slice(0, 8);
  const stamp = Date.now().toString(36);
  return `${version}-${wasmDigest}-${stamp}`;
}

export function writeVersionMetadata(outDir, version, buildId) {
  const payload =
    JSON.stringify(
      {
        version,
        buildId,
        builtAt: new Date().toISOString(),
      },
      null,
      2,
    ) + "\n";

  const publicVersionPath = resolve(frontendDir, "public", "version.json");
  writeFileSync(publicVersionPath, payload, "utf8");

  const distVersionPath = resolve(frontendDir, outDir, "version.json");
  writeFileSync(distVersionPath, payload, "utf8");
}

export function stampServiceWorker(outDir, buildId, version = readAppVersion()) {
  writeVersionMetadata(outDir, version, buildId);
  const swPath = resolve(frontendDir, outDir, "sw.js");
  if (!existsSync(swPath)) return;
  const source = readFileSync(swPath, "utf8");
  const stamped = source.replaceAll("__BUILD_ID__", buildId);
  writeFileSync(swPath, stamped, "utf8");
}
