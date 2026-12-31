/** What a setup made by NSIS holds, as the player's PC will unpack it. Only the
 *  way Tauri makes them is known: one block, compressed with LZMA. */

const MARK = Buffer.concat([Buffer.from([0xef, 0xbe, 0xad, 0xde]), Buffer.from("NullsoftInst")]);
/** Far more than Playprint weighs. */
const MAX_BYTES = 400 << 20;

export function unpack(setup) {
  const mark = setup.indexOf(MARK);
  if (mark < 0) throw new Error("This is not a setup made by NSIS.");
  // After the mark: the size of the header and the one of all that follows.
  const start = mark + MARK.length + 8;
  if (setup[start] !== 0x5d) throw new Error("This setup is not compressed as expected.");
  return decodeLzma(setup.subarray(start));
}

/** LZMA with its five bytes of properties, and a mark at the end of the data. */
export function decodeLzma(input) {
  const [first] = input;
  const lc = first % 9;
  const rest = (first - lc) / 9;
  const lp = rest % 5;
  const pb = (rest - lp) / 5;
  let at = 5;
  let range = 0xffffffff;
  let code = 0;
  const next = () => {
    if (at >= input.length) throw new Error("This setup is cut.");
    return input[at++];
  };
  for (let i = 0; i < 5; i++) code = ((code << 8) | next()) >>> 0;

  const probabilities = (size) => new Uint16Array(size).fill(1024);
  const bit = (table, index) => {
    const bound = (range >>> 11) * table[index];
    let got;
    if (code < bound) {
      range = bound;
      table[index] += (2048 - table[index]) >> 5;
      got = 0;
    } else {
      range -= bound;
      code -= bound;
      table[index] -= table[index] >> 5;
      got = 1;
    }
    if (range < 0x1000000) {
      range = (range << 8) >>> 0;
      code = ((code << 8) | next()) >>> 0;
    }
    return got;
  };
  const direct = (count) => {
    let value = 0;
    for (let i = 0; i < count; i++) {
      range >>>= 1;
      const got = code >= range ? 1 : 0;
      if (got) code -= range;
      value = value * 2 + got;
      if (range < 0x1000000) {
        range = (range << 8) >>> 0;
        code = ((code << 8) | next()) >>> 0;
      }
    }
    return value;
  };
  const tree = (table, bits, from = 0) => {
    let node = 1;
    for (let i = 0; i < bits; i++) node = node * 2 + bit(table, from + node);
    return node - (1 << bits);
  };
  const reverse = (table, bits, from) => {
    let node = 1;
    let value = 0;
    for (let i = 0; i < bits; i++) {
      const got = bit(table, from + node);
      node = node * 2 + got;
      value |= got << i;
    }
    return value;
  };
  const lengths = () => ({
    choice: probabilities(2),
    low: probabilities(16 << 3),
    mid: probabilities(16 << 3),
    high: probabilities(256),
  });
  const length = (of, place) => {
    if (!bit(of.choice, 0)) return tree(of.low, 3, place << 3);
    if (!bit(of.choice, 1)) return 8 + tree(of.mid, 3, place << 3);
    return 16 + tree(of.high, 8);
  };

  const literals = probabilities(0x300 << (lc + lp));
  const isMatch = probabilities(12 << 4);
  const isRep = probabilities(12);
  const isRep0 = probabilities(12);
  const isRep1 = probabilities(12);
  const isRep2 = probabilities(12);
  const isLong = probabilities(12 << 4);
  const slots = probabilities(4 << 6);
  const special = probabilities(128);
  const align = probabilities(16);
  const [matches, reps] = [lengths(), lengths()];

  let out = Buffer.alloc(Math.max(input.length * 4, 1 << 16));
  let size = 0;
  let state = 0;
  let [rep0, rep1, rep2, rep3] = [0, 0, 0, 0];
  const room = (count) => {
    if (size + count > MAX_BYTES) throw new Error("This setup is far too large.");
    if (size + count > out.length) out = Buffer.concat([out], (size + count) * 2);
  };

  for (;;) {
    const place = size & ((1 << pb) - 1);
    if (!bit(isMatch, (state << 4) + place)) {
      room(1);
      const before = size > 0 ? out[size - 1] : 0;
      const from =
        0x300 * (((size & ((1 << lp) - 1)) << lc) + (before >> (8 - lc)));
      let symbol = 1;
      if (state >= 7) {
        let matched = out[size - rep0 - 1];
        while (symbol < 0x100) {
          const expected = (matched >> 7) & 1;
          matched <<= 1;
          const got = bit(literals, from + ((1 + expected) << 8) + symbol);
          symbol = (symbol << 1) | got;
          if (expected !== got) break;
        }
      }
      while (symbol < 0x100) symbol = (symbol << 1) | bit(literals, from + symbol);
      out[size++] = symbol & 0xff;
      state = state < 4 ? 0 : state < 10 ? state - 3 : state - 6;
      continue;
    }
    let count;
    if (bit(isRep, state)) {
      if (!bit(isRep0, state)) {
        if (!bit(isLong, (state << 4) + place)) {
          room(1);
          out[size] = out[size - rep0 - 1];
          size++;
          state = state < 7 ? 9 : 11;
          continue;
        }
      } else {
        let distance;
        if (!bit(isRep1, state)) distance = rep1;
        else {
          if (!bit(isRep2, state)) distance = rep2;
          else [distance, rep3] = [rep3, rep2];
          rep2 = rep1;
        }
        [rep1, rep0] = [rep0, distance];
      }
      count = length(reps, place);
      state = state < 7 ? 8 : 11;
    } else {
      [rep3, rep2, rep1] = [rep2, rep1, rep0];
      count = length(matches, place);
      state = state < 7 ? 7 : 10;
      const slot = tree(slots, 6, Math.min(count, 3) << 6);
      if (slot < 4) rep0 = slot;
      else {
        const bits = (slot >> 1) - 1;
        rep0 = (2 | (slot & 1)) * 2 ** bits;
        if (slot < 14) rep0 += reverse(special, bits, rep0 - slot);
        else rep0 += direct(bits - 4) * 16 + reverse(align, 4, 0);
      }
      if (rep0 === 0xffffffff) return out.subarray(0, size);
    }
    count += 2;
    if (rep0 >= size) throw new Error("This setup is damaged.");
    room(count);
    // One at a time: the source may be what was just written.
    for (let i = 0; i < count; i++, size++) out[size] = out[size - rep0 - 1];
  }
}
