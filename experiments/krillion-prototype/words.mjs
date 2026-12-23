// host/words.ts
function input(p, box, w, h, mean, std) {
  const [x0, y0, bw, bh] = box, out = new Float32Array(3 * w * h), { data, width, height } = p;
  for (let y = 0; y < h; y++) {
    const sy = Math.min(height - 1, Math.max(0, y0 + (y + 0.5) * bh / h - 0.5)), ya = Math.floor(sy), yb = Math.min(height - 1, ya + 1), fy = sy - ya;
    for (let x = 0; x < w; x++) {
      const sx = Math.min(width - 1, Math.max(0, x0 + (x + 0.5) * bw / w - 0.5)), xa = Math.floor(sx), xb = Math.min(width - 1, xa + 1), fx = sx - xa;
      const spots = [(ya * width + xa) * 4, (ya * width + xb) * 4, (yb * width + xa) * 4, (yb * width + xb) * 4];
      const share = [(1 - fx) * (1 - fy), fx * (1 - fy), (1 - fx) * fy, fx * fy];
      for (let c = 0; c < 3; c++) {
        let v = 0;
        for (let i = 0; i < 4; i++) v += data[spots[i] + 2 - c] * data[spots[i] + 3] / 255 * share[i];
        out[c * w * h + y * w + x] = (v / 255 - mean[c]) / std[c];
      }
    }
  }
  return out;
}
function boxes(map, w, h) {
  const seen = new Uint8Array(w * h), found = [], stack = [];
  for (let i = 0; i < map.length; i++) {
    if (seen[i] || map[i] < 0.3) continue;
    let x0 = w, x1 = 0, y0 = h, y1 = 0, sum = 0, count = 0;
    stack.push(i);
    seen[i] = 1;
    while (stack.length) {
      const at = stack.pop(), x = at % w, y = (at - x) / w;
      x0 = Math.min(x0, x);
      x1 = Math.max(x1, x);
      y0 = Math.min(y0, y);
      y1 = Math.max(y1, y);
      sum += map[at];
      count++;
      for (const [next, ok] of [[at - 1, x > 0], [at + 1, x < w - 1], [at - w, y > 0], [at + w, y < h - 1]]) if (ok && !seen[next] && map[next] >= 0.3) {
        seen[next] = 1;
        stack.push(next);
      }
    }
    const bw = x1 - x0 + 1, bh = y1 - y0 + 1;
    if (count < 12 || sum / count < 0.5) continue;
    const grow = bw * bh * 1.7 / (2 * (bw + bh));
    found.push([Math.max(0, x0 - grow), Math.max(0, y0 - grow), Math.min(w, x1 + 1 + grow), Math.min(h, y1 + 1 + grow)]);
  }
  return found;
}
async function findWords(p, { ort, find, read, letters }) {
  const scale = Math.min(p.width < 900 ? 2 : 1, 1920 / Math.max(p.width, p.height));
  const w = Math.max(32, Math.round(p.width * scale / 32) * 32), h = Math.max(32, Math.round(p.height * scale / 32) * 32);
  const run = async (model, data, w2, h2) => {
    const r = await model.run({ [model.inputNames[0]]: new ort.Tensor("float32", data, [1, 3, h2, w2]) });
    return r[model.outputNames[0]];
  };
  const map = await run(find, input(p, [0, 0, p.width, p.height], w, h, [0.406, 0.456, 0.485], [0.225, 0.224, 0.229]), w, h);
  const lines = [];
  for (const [x0, y0, x1, y1] of boxes(map.data, w, h)) {
    const box = [x0 * p.width / w, y0 * p.height / h, (x1 - x0) * p.width / w, (y1 - y0) * p.height / h];
    const wide = Math.min(2400, Math.max(48, Math.round(48 * box[2] / box[3])));
    const { data, dims } = await run(read, input(p, box, wide, 48, [0.5, 0.5, 0.5], [0.5, 0.5, 0.5]), wide, 48);
    let text = "", last = 0, sure = 0;
    for (let t = 0; t < dims[1]; t++) {
      let best = 0, top = -Infinity;
      for (let k = 0; k < dims[2]; k++) {
        const v = data[t * dims[2] + k];
        if (v > top) {
          top = v;
          best = k;
        }
      }
      if (best && best !== last) {
        text += letters[best - 1] ?? "";
        sure += top;
      }
      last = best;
    }
    if (text.trim() && sure / text.length > 0.5) lines.push({ text: text.trim(), x: x0 / w, y: y0 / h });
  }
  return lines.sort((a, b) => a.y - b.y || a.x - b.x);
}
export {
  findWords
};
