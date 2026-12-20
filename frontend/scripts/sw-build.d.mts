export function readAppVersion(): string;
export function computeBuildId(): string;
export function writeVersionMetadata(outDir: string, version: string, buildId: string): void;
export function stampServiceWorker(outDir: string, buildId: string, version?: string): void;
