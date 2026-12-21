import { existsSync, globSync, readFileSync, statSync } from "node:fs";
import { dirname, join } from "node:path";

// whole.ts writes manifest.json last, in its finally block, with complete: true only
// after every trace, value and coverage file is on disk; a failed run writes false.
const valueFiles = ["inputs.bin.gz", "expected.bin.gz"];

export type Captures = { complete: string[]; incomplete: string[] };

function hasCompleteManifest(directory: string) {
  const manifest = join(directory, "manifest.json");
  if (!existsSync(manifest)) return false;
  try {
    return JSON.parse(readFileSync(manifest, "utf8")).complete === true;
  } catch {
    return false;
  }
}

function hasValueFiles(directory: string) {
  return valueFiles.every(file => existsSync(join(directory, file))) &&
    globSync(join(directory, "*.pb2trace")).length > 0;
}

// A finished scan (PB2_SNAPSHOTS=scan) records windows.json and no values to replay.
function isScan(directory: string) {
  return existsSync(join(directory, "windows.json")) &&
    !valueFiles.some(file => existsSync(join(directory, file)));
}

// Capture directories under a local root: two levels deep (matrix/scene), plus any
// directory holding a capture file, so a capture that has written nothing yet counts.
export function valueCaptures(root: string): Captures {
  const directories = new Set<string>();
  for (const path of globSync(join(root, "*/*"))) {
    if (statSync(path).isDirectory()) directories.add(path);
  }
  for (const file of ["manifest.json", ...valueFiles, "*.pb2trace"]) {
    for (const path of globSync(join(root, "**", file))) directories.add(dirname(path));
  }
  const captures: Captures = { complete: [], incomplete: [] };
  for (const directory of [...directories].sort()) {
    const isFinished = hasCompleteManifest(directory);
    if (isFinished && hasValueFiles(directory)) {
      captures.complete.push(directory);
      continue;
    }
    if (isFinished && isScan(directory)) continue;
    captures.incomplete.push(directory);
  }
  return captures;
}
