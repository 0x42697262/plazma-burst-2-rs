import {
  lstat,
  mkdir,
  mkdtemp,
  readFile,
  rename,
  symlink,
  writeFile,
} from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { build, checkFlash, digest, files, pinChallenge, verify } from "#oracle/source";

const { values } = parseArgs({
  options: { from: { type: "string" }, flash: { type: "string" } },
});
const destination = resolve("game");
const timeout = 30000;
async function present(path: string) {
  try {
    await lstat(path);
    return true;
  } catch (error) {
    if (error instanceof Error && "code" in error && error.code === "ENOENT")
      return false;
    throw error;
  }
}

async function obtain(name: string) {
  if (values.from) return readFile(join(values.from, name));
  const path = name.split("/").map(encodeURIComponent).join("/");
  const response = await fetch(
    "https://www.plazmaburst2.com/h5/versions/" + build + "/" + path,
    { signal: AbortSignal.timeout(timeout), redirect: "error" },
  );
  if (!response.ok) throw Error(name + " " + response.status);
  return pinChallenge(name, Buffer.from(await response.arrayBuffer()));
}

if (!(await present(destination))) {
  await mkdir("target", { recursive: true });
  const staging = await mkdtemp("target/game-");
  for (const [name, hash] of files) {
    const data = await obtain(name);
    if (digest(data) !== hash) throw Error("Mismatch " + name);
    const output = join(staging, name);
    await mkdir(dirname(output), { recursive: true });
    await writeFile(output, data, { flag: "wx" });
  }
  await rename(staging, destination);
}
await verify(destination);
if (values.flash) {
  await checkFlash(values.flash);
  if (!(await present("flash")))
    await symlink(resolve(values.flash), "flash", "dir");
}
if (await present("flash")) await checkFlash("flash");
console.log(build, files.size, "files verified");
