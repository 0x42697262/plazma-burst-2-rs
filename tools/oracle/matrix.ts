import { spawn } from "node:child_process";
import { mkdir } from "node:fs/promises";
import { once } from "node:events";
import { scenarios } from "#oracle/input";

const root = process.argv[2];
await mkdir(root);
for (const scene of scenarios.slice(1)) {
  for (const quality of ["full", "lite"]) {
    await Promise.all(
      ["20", "30", "60"].map(async (rate) => {
        const destination = root + "/" + [scene, rate, quality].join("-");
        const child = spawn(
          process.execPath,
          ["tools/oracle/whole.ts", destination, rate, quality, "24", scene],
          { timeout: 130000, stdio: "inherit" },
        );
        const [status] = await once(child, "exit");
        if (status !== 0) {
          console.error("Rejected", destination);
          process.exitCode = 1;
        }
      }),
    );
  }
}
