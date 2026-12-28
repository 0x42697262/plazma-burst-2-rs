/**
 * Runs inside a paused frame. Only read data descriptors, preserving holes and
 * aliases. With `inherited`, a property an object does not own is read from
 * the first prototype that holds it as data, and a clip's `visible` from the
 * field its getter returns. `clock` is `Date.now()` at the pause: virtual time stands still while
 * a task runs, so it is the value the sampled call reads. In a replay it is
 * the last `Date.now` value the stream served.
 *
 * `displaySkipped` lists keys not read on a display object (an instance of
 * flash.js's MovieClip, game/scripts/flash.js:552): the display tree
 * (`parent`, `children`), its drawing and its listeners, which lead from
 * one clip to every clip of the stage; with it, the window's index keys,
 * which name its frames, are skipped too. A sample that reaches more than
 * `limit` objects fails instead of exhausting the page.
 */
export function sampleValues(args, globals, properties, inherited = false, displaySkipped = [],
  limit = Infinity) {
  const objects = [];
  const seen = new Map();
  const numbers = new Float64Array(1);
  const words = new Uint32Array(numbers.buffer);
  // Debug-evaluate checks every operation for side effects, which makes a
  // descriptor lookup per listed key per object take minutes on a campaign
  // level (150 s for one whole frame of c7a): an object is asked only for
  // the listed keys it or its prototypes have, in the listed order, which
  // gives the same fields.
  const positions = new Map();
  for (const [position, key] of properties.entries()) {
    const name = String(key);
    if (!positions.has(name)) positions.set(name, []);
    positions.get(name).push(position);
  }
  const objectPrototype = Object.prototype;
  const objectMethods = Object.getOwnPropertyNames(objectPrototype).filter(name => {
    const descriptor = Object.getOwnPropertyDescriptor(objectPrototype, name);
    return descriptor !== undefined && typeof descriptor.value === "function";
  });
  const prototypeNames = new Map();
  function namesOf(value) {
    const names = new Set(Object.getOwnPropertyNames(value));
    for (let owner = Object.getPrototypeOf(value); inherited && owner &&
      owner !== Object.prototype; owner = Object.getPrototypeOf(owner)) {
      if (!prototypeNames.has(owner)) prototypeNames.set(owner, Object.getOwnPropertyNames(owner));
      for (const name of prototypeNames.get(owner)) names.add(name);
    }
    return names;
  }
  const skipped = new Set(displaySkipped);
  function listedKeys(value, isDisplay) {
    const found = [];
    for (const name of namesOf(value))
      for (const position of positions.get(name) ?? []) found.push(position);
    found.sort((left, right) => left - right);
    const keys = found.map(position => properties[position]);
    if (!isDisplay) return keys;
    return keys.filter(key => !skipped.has(key));
  }
  function encode(value) {
    if (value === undefined) return ["undefined"];
    if (value === null) return null;
    if (typeof value === "number") {
      numbers[0] = value;
      return ["bits", words[0], words[1]];
    }
    // A method of Object.prototype, which a map can put into a level
    // variable (level_variables["toString"]), is recorded with its name,
    // and Object.prototype itself (level_variables["__proto__"]) as such.
    if (typeof value === "function") {
      const method = objectMethods.find(name => objectPrototype[name] === value);
      return method === undefined ? ["function"] : ["function", method];
    }
    if (value === objectPrototype) return ["prototype"];
    if (typeof value !== "object") return value;
    if (seen.has(value)) return ["ref", seen.get(value)];
    if (objects.length >= limit) throw Error("More than " + limit + " objects");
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
    // A Set, such as the gravitator decorations $ТeНMl (frame2.js:43212),
    // in insertion order.
    if (value instanceof Set) record.values = [...value].map(encode);
    const isDisplay = displaySkipped.length > 0 && typeof MovieClip === "function" && value instanceof MovieClip;
    let keys;
    if (Array.isArray(value) || ArrayBuffer.isView(value)) {
      record.length = value.length;
      keys = Object.keys(value);
    } else keys = listedKeys(value, isDisplay);
    // The window answers an index with its frames through an indexed
    // getter, which debug-evaluate refuses as a possible side effect.
    if (displaySkipped.length && value === globalThis)
      keys = keys.filter(key => !/^[0-9]+$/.test(String(key)));
    for (const key of keys) {
      let descriptor = Object.getOwnPropertyDescriptor(value, key);
      // A clip that never set a property reads the prototype's data value.
      for (let owner = Object.getPrototypeOf(value); inherited && !descriptor && owner &&
        owner !== Object.prototype; owner = Object.getPrototypeOf(owner))
        descriptor = Object.getOwnPropertyDescriptor(owner, key);
      // MovieClip's visible getter returns the data field _visible
      // (game/scripts/flash.js:622–625): read that field, not the getter.
      if (inherited && key === "visible" && descriptor && !("value" in descriptor))
        descriptor = Object.getOwnPropertyDescriptor(value, "_visible");
      // A gun's picken_by is an accessor whose getter only returns the value
      // its closure keeps (game/scripts/frame2.js:8864–8867): read it.
      if (key === "picken_by" && descriptor && typeof descriptor.get === "function")
        fields.push([key, encode(descriptor.get.call(value))]);
      // TrackNaNProperty (game/scripts/libs/tools.js:331–355) turns a
      // projectile's x, y, nx, ny and more into accessors whose getter
      // only returns the value its closure keeps: read it.
      else if (descriptor && typeof descriptor.get === "function" &&
        /^\(\)=>\s*\{\s*return v;\s*\}$/.test(descriptor.get.toString()))
        fields.push([key, encode(descriptor.get.call(value))]);
      else if (descriptor && "value" in descriptor)
        fields.push([key, encode(descriptor.value)]);
    }
    return ["ref", index];
  }
  // A replay or recording (replay-page.ts) wraps Date.now; its
  // observerClock reads the clock without moving the stream.
  const clock = Date.now.observerClock ?? Date.now;
  // The page's local time zone, which new Date(year, month, day) reads
  // (browser.ts timeZone).
  const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  return { args: args.map(encode), globals: globals.map(encode), objects, clock: clock(), timeZone };
}
