export function block(bytes: Buffer) {
  const size = Buffer.alloc(4);
  size.writeUInt32BE(bytes.length);
  return Buffer.concat([size, bytes]);
}

export function encode(value: unknown) {
  const json = JSON.stringify(value);
  const parts: Buffer[] = [];
  let cursor = 0;
  for (const word of json.matchAll(/"([0-9a-f]{16})"/g)) {
    parts.push(
      Buffer.from(json.slice(cursor, word.index)),
      Buffer.from([255]),
      Buffer.from(word[1], "hex"),
    );
    cursor = word.index + word[0].length;
  }
  parts.push(Buffer.from(json.slice(cursor)));
  return block(Buffer.concat(parts));
}
