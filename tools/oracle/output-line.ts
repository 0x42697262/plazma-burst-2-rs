import { writeSync } from "node:fs";

// One output line, written synchronously: a reader on a pipe takes the
// whole frame's samples (megabytes each) slower than they are made, and
// console.log queued them until the process ended with the output cut at
// the pipe's 128 KB (the input-script segments). The readers write every
// sample line through it, so their heap holds one capture and no queue of
// lines the replay has not read yet (the trigger runner's queue held 3 GB).
export function writeLine(text: string, descriptor = 1) {
  const bytes = Buffer.from(text + "\n");
  let written = 0;
  while (written < bytes.length) {
    try {
      written += writeSync(descriptor, bytes, written);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "EAGAIN") throw error;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 1);
    }
  }
}
