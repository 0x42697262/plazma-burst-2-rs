/**
 * Runs inside a paused frame. Only read data descriptors, preserving holes and
 * aliases. `clock` is `Date.now()` at the pause: virtual time stands still while
 * a task runs, so it is the value the sampled call reads.
 */
export function sampleValues(args, globals, properties) {
  const objects = [];
  const seen = new Map();
  const numbers = new Float64Array(1);
  const words = new Uint32Array(numbers.buffer);
  function encode(value) {
    if (value === undefined) return ["undefined"];
    if (value === null) return null;
    if (typeof value === "number") {
      numbers[0] = value;
      return ["bits", words[0], words[1]];
    }
    if (typeof value === "function") return ["function"];
    if (typeof value !== "object") return value;
    if (seen.has(value)) return ["ref", seen.get(value)];
    const index = objects.length;
    seen.set(value, index);
    const fields = [];
    const record = { fields };
    objects.push(record);
    if (value instanceof Map) {
      record.entries = [];
      for (const [key, element] of value)
        record.entries.push([encode(key), encode(element)]);
    }
    let keys = properties;
    if (Array.isArray(value) || ArrayBuffer.isView(value)) {
      record.length = value.length;
      keys = Object.keys(value);
    }
    for (const key of keys) {
      const descriptor = Object.getOwnPropertyDescriptor(value, key);
      if (descriptor && "value" in descriptor)
        fields.push([key, encode(descriptor.value)]);
    }
    return ["ref", index];
  }
  return { args: args.map(encode), globals: globals.map(encode), objects, clock: Date.now() };
}
