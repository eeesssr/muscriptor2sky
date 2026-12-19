/*!
 * sky-core.js -- muscriptor2sky 网页版核心
 * ========================================
 *
 * 这是 muscriptor2sky/core.py 的 1:1 JavaScript 移植。
 * 目标：同一份 MIDI + 同一组参数，输出与 Python 版**逐字节一致**。
 *
 * 为什么要有它：网页版要在浏览器里本地完成转换，不能上传文件、
 * 不能依赖后端。所以核心算法必须能在 JS 里跑。
 *
 * 设计约束：
 *   1. 零依赖，不引入任何 npm 包，不用构建工具。
 *   2. 经典脚本（非 ES module），file:// 双击也能用。
 *   3. 不发起任何网络请求 —— 文件永远不离开用户的设备。
 *
 * 与 Python 的差异都集中在几个「必须照做」的点上，每个都写了注释：
 *   - pyRound：Python round() 是 half-to-even，JS Math.round() 是 half-up
 *   - pyMod：Python % 对负数返回非负，JS % 返回负
 *   - pyFloatStr：Python json.dumps(300.0) 是 "300.0"，JS 是 "300"
 *   - utf16le：浏览器 TextEncoder 只支持 UTF-8
 *
 * 许可证：MIT
 */

(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory();
  else root.SkyCore = factory();
})(typeof self !== 'undefined' ? self : this, function () {
  'use strict';

  // 网页版独立编号，不是主仓库的版本号。
  // 主仓库（Python 包）版本见 pyproject.toml，两者不要混。
  var VERSION = '1.7.0_web';

  // ============================================================ 常量

  var MAJOR_STEPS = [0, 2, 4, 5, 7, 9, 11];
  var DEGREE_NAMES = ['1', '2', '3', '4', '5', '6', '7',
                      "1'", "2'", "3'", "4'", "5'", "6'", "7'",
                      "1''"];
  var CONSONANT = { 0: 1, 3: 1, 4: 1, 5: 1, 7: 1, 8: 1, 9: 1 };

  // 虚音表（实验性）：目标音级 -> [键索引 a, 键索引 b, 音分误差, 说明]
  // 详见 core.py 的注释 —— 差音在物理上会被基音掩蔽，听感通常是「按错的两个音」。
  var VIRTUAL_NOTE_TABLE = {
    1: [6, 14, 5.5, '差音 B4+C6 -> C#5'],
    3: [3, 9, 6.1, '差音 F4+E5 -> D#4'],
    6: [2, 10, 5.5, '差音 E4+F5 -> F#4'],
    8: null,
    10: [0, 6, 6.1, '差音 C4+B4 -> A#3']
  };

  function virtualPairFor(pitchClass) {
    var v = VIRTUAL_NOTE_TABLE[pyMod(pitchClass, 12)];
    return v === undefined ? null : v;
  }

  var BEAT_SUBDIVISION = 16;

  // ============================================================ 数学工具

  // Python 的 round() 是「四舍六入五成双」，JS 的 Math.round() 是「四舍五入」。
  // 本算法里 round(pos * cell) 真的会撞上 .5：
  //   cell=500、pos=2/16 -> 62.5 -> Python 给 62，JS 给 63。
  // 差 1 毫秒就会让 gcd 塌成 1，SkyStudio 直接判谱面无效。
  function pyRound(x) {
    if (!isFinite(x)) return x;
    var f = Math.floor(x);
    var d = x - f;
    if (d > 0.5) return f + 1;
    if (d < 0.5) return f;
    return (f % 2 === 0) ? f : f + 1;
  }

  // Python 的 % 对负数返回非负结果，JS 的 % 返回负数。
  function pyMod(a, b) {
    var r = a % b;
    return r < 0 ? r + b : r;
  }

  function gcd(a, b) {
    a = Math.abs(a); b = Math.abs(b);
    while (b) { var t = a % b; a = b; b = t; }
    return a;
  }

  // Python 的 round(x, 9)，只用于 pickTranspose 的比较。
  // 相邻候选的差异 >= 1/total >= 7.6e-4，远大于 1e-9，所以这里不必精确到 ulp。
  function roundTo9(x) { return pyRound(x * 1e9) / 1e9; }

  // 60000 的因数里适合当 bpm 的那些（保证 60000/bpm 是整数毫秒）
  var _BPM_DIVISORS = (function () {
    var out = [];
    for (var b = 30; b <= 400; b++) if (60000 % b === 0) out.push(b);
    return out;
  })();

  // ============================================================ 15 键

  function buildKeys(root, count) {
    if (root === undefined || root === null) root = 60;
    if (count === undefined || count === null) count = 15;
    var keys = [];
    var octave = 0;
    var i = 0;
    while (keys.length < count) {
      keys.push(root + octave * 12 + MAJOR_STEPS[pyMod(i, 7)]);
      i += 1;
      if (i % 7 === 0) octave += 1;
    }
    return keys;
  }

  function keyId(index, layer) {
    if (layer === undefined || layer === null) layer = 1;
    return layer + 'Key' + index;
  }

  // ============================================================ 字节工具

  function readU32(b, p) {
    return ((b[p] << 24) | (b[p + 1] << 16) | (b[p + 2] << 8) | b[p + 3]) >>> 0;
  }

  function readVarlen(b, pos, end) {
    var val = 0;
    while (true) {
      if (pos >= end) throw new Error('MIDI 变长字段不完整');
      var byte = b[pos];
      pos += 1;
      val = val * 128 + (byte & 0x7F);
      if (!(byte & 0x80)) return { value: val, pos: pos };
    }
  }

  function writeVarlen(v) {
    var out = [v & 0x7F];
    v = Math.floor(v / 128);
    while (v > 0) {
      out.unshift(0x80 | (v & 0x7F));
      v = Math.floor(v / 128);
    }
    return out;
  }

  function pushBytes(arr, bytes) {
    for (var i = 0; i < bytes.length; i++) arr.push(bytes[i]);
  }

  function toU8(bytes) {
    if (bytes instanceof Uint8Array) return bytes;
    if (bytes && bytes.buffer) return new Uint8Array(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    return new Uint8Array(bytes);
  }

  // ============================================================ MIDI 读取

  function readMidi(input) {
    var bytes = toU8(input);
    if (bytes.length < 14 ||
        bytes[0] !== 0x4D || bytes[1] !== 0x54 || bytes[2] !== 0x68 || bytes[3] !== 0x64) {
      throw new Error('不是标准 MIDI 文件（缺少 MThd 头）');
    }
    var hdrLen = readU32(bytes, 4);
    var ntrk = (bytes[10] << 8) | bytes[11];
    var division = (bytes[12] << 8) | bytes[13];
    if (!division || hdrLen < 6 || 8 + hdrLen > bytes.length) throw new Error('无效的 MIDI 文件头或 PPQ');
    if (division & 0x8000) throw new Error('不支持 SMPTE 时间格式');

    var m = { notes: [], ppq: division, tempos: [], drums: 0, ntracks: ntrk };
    var pos = 8 + hdrLen;

    for (var trkI = 0; trkI < ntrk; trkI++) {
      if (pos + 8 > bytes.length) throw new Error('MIDI 轨道头缺失或不完整');
      if (bytes[pos] !== 0x4D || bytes[pos + 1] !== 0x54 ||
          bytes[pos + 2] !== 0x72 || bytes[pos + 3] !== 0x6B) throw new Error('MIDI 轨道头缺失或不完整');
      var ln = readU32(bytes, pos + 4);
      var trkStart = pos + 8;
      var trkEnd = trkStart + ln;
      if (trkEnd > bytes.length) throw new Error('MIDI 轨道不完整');
      pos = trkStart + ln;

      var i = trkStart;
      var tick = 0;
      var status = null;
      var active = new Map();   // ch*128+pitch -> {tick, vel}，Map 保持插入顺序

      while (i < trkEnd) {
        var r = readVarlen(bytes, i, trkEnd);
        tick += r.value;
        i = r.pos;
        if (i >= trkEnd) break;
        var b0 = bytes[i];
        if (b0 & 0x80) { status = b0; i += 1; }
        else if (status === null) { i += 1; continue; }

        if (status === 0xFF) {
          if (i >= trkEnd) throw new Error('MIDI 元事件不完整');
          var mtype = bytes[i];
          i += 1;
          var lr = readVarlen(bytes, i, trkEnd);
          var ln2 = lr.value;
          i = lr.pos;
          var payload = i;
          i += ln2;
          if (i > trkEnd) throw new Error('MIDI 元事件长度超出轨道');
          if (mtype === 0x51 && ln2 === 3) {
            m.tempos.push([tick, (bytes[payload] << 16) | (bytes[payload + 1] << 8) | bytes[payload + 2]]);
          }
          status = null;
          continue;
        }

        if (status === 0xF0 || status === 0xF7) {
          var lr2 = readVarlen(bytes, i, trkEnd);
          i = lr2.pos + lr2.value;
          status = null;
          continue;
        }

        var hi = status & 0xF0;
        var ch = status & 0x0F;
        if (hi === 0xC0 || hi === 0xD0) { i += 1; continue; }
        if (i + 1 >= trkEnd) break;
        var d1 = bytes[i], d2 = bytes[i + 1];
        i += 2;

        if (ch === 9) {
          if (hi === 0x90 && d2 > 0) m.drums += 1;
          continue;
        }

        var key2 = ch * 128 + d1;
        if (hi === 0x90 && d2 > 0) {
          if (!active.has(key2)) active.set(key2, []);
          active.get(key2).push({ tick: tick, vel: d2 });
        } else if (hi === 0x80 || (hi === 0x90 && d2 === 0)) {
          if (active.has(key2) && active.get(key2).length) {
            var queue = active.get(key2);
            var a = queue.shift();
            if (!queue.length) active.delete(key2);
            m.notes.push({
              start: a.tick,
              dur: Math.max(tick - a.tick, 1),
              pitch: d1, vel: a.vel, ch: ch, track: trkI
            });
          }
        }
      }

      var tailDur = Math.max(Math.floor(division / 4), 1);
      active.forEach(function (queue, key3) {
        queue.forEach(function (a) {
          m.notes.push({
            start: a.tick, dur: tailDur,
            pitch: pyMod(key3, 128), vel: a.vel,
            ch: Math.floor(key3 / 128), track: trkI
          });
        });
      });
    }

    m.notes.sort(function (a, b) { return (a.start - b.start) || (a.pitch - b.pitch); });
    return m;
  }

  // ============================================================ tick -> 毫秒

  function TempoMap(ppq, tempos) {
    if (!(ppq > 0)) throw new Error('PPQ 必须大于 0');
    this.ppq = ppq;
    this.segs = [];
    var changes = new Map([[0, 500000]]);
    (tempos || []).forEach(function (event) { changes.set(event[0], event[1]); });
    var starts = Array.from(changes.keys()).sort(function (a, b) { return a - b; });
    var prevTick = 0, prevUs = 0, elapsed = 0;
    for (var i = 0; i < starts.length; i++) {
      var tick = starts[i], us = changes.get(tick);
      if (tick < 0 || !(us > 0)) throw new Error('无效的 MIDI 速度事件');
      if (us === prevUs) continue;
      elapsed += (tick - prevTick) * prevUs;
      this.segs.push([tick, elapsed, us]);
      prevTick = tick;
      prevUs = us;
    }
  }

  TempoMap.prototype.segment = function (tick) {
    var lo = 0, hi = this.segs.length;
    while (lo < hi) {
      var mid = Math.floor((lo + hi) / 2);
      if (this.segs[mid][0] <= tick) lo = mid + 1;
      else hi = mid;
    }
    return Math.max(0, lo - 1);
  };

  TempoMap.prototype.toMs = function (tick) {
    var cur = this.segs[this.segment(tick)];
    return (cur[1] + (tick - cur[0]) * cur[2]) / this.ppq / 1000.0;
  };

  TempoMap.prototype.msPerBeat = function () {
    return this.segs[0][2] / 1000.0;
  };

  function selectMelody(notes, ppq) {
    var byOnset = new Map();
    for (var i = 0; i < notes.length; i++) {
      var n = notes[i];
      if (!byOnset.has(n.start)) byOnset.set(n.start, []);
      byOnset.get(n.start).push(n);
    }
    var onsets = Array.from(byOnset.keys()).sort(function (a, b) { return a - b; });
    var phrases = [];
    for (i = 0; i < onsets.length; i++) {
      var onset = onsets[i];
      if (!phrases.length || onset - phrases[phrases.length - 1][phrases[phrases.length - 1].length - 1][0].start > ppq * 2) {
        phrases.push([]);
      }
      phrases[phrases.length - 1].push(byOnset.get(onset).slice().sort(function (a, b) {
        return (a.pitch - b.pitch) || (a.track - b.track);
      }));
    }
    var selected = [];
    for (var ph = 0; ph < phrases.length; ph++) {
      var phrase = phrases[ph], costs = [], back = [];
      for (i = 0; i < phrase.length; i++) {
        var candidates = phrase[i], high = candidates[0].pitch;
        for (var h = 1; h < candidates.length; h++) high = Math.max(high, candidates[h].pitch);
        var row = [], prevRow = [];
        for (var j = 0; j < candidates.length; j++) {
          var note = candidates[j];
          var local = ((high - note.pitch) * 240 - note.vel) * ppq - Math.min(note.dur, 4 * ppq) * 240;
          if (i === 0) { row.push(local); prevRow.push(-1); continue; }
          var prevCandidates = phrase[i - 1], best = Infinity, bestIndex = -1;
          for (var k = 0; k < prevCandidates.length; k++) {
            var prevNote = prevCandidates[k];
            var leap = Math.abs(note.pitch - prevNote.pitch);
            var transition = leap * 140 + Math.max(0, leap - 7) * 700;
            if (note.track !== prevNote.track) transition += 2500;
            var value = costs[k] + transition * ppq + local;
            if (value < best) { best = value; bestIndex = k; }
          }
          row.push(best); prevRow.push(bestIndex);
        }
        costs = row;
        back.push(prevRow);
      }
      var index = 0;
      for (i = 1; i < costs.length; i++) {
        if (costs[i] < costs[index]) index = i;
      }
      var path = [index];
      for (i = phrase.length - 1; i > 0; i--) { index = back[i][index]; path.push(index); }
      for (i = 0; i < phrase.length; i++) selected.push(phrase[i][path[phrase.length - 1 - i]]);
    }
    return selected;
  }

  function mapMelodyPath(melody, transpose, keys, ppq, directions) {
    var byPc = {}, result = new Map();
    keys.forEach(function (key) {
      var pc = pyMod(key, 12);
      if (!byPc[pc]) byPc[pc] = [];
      byPc[pc].push(key);
    });
    var start = 0;
    while (start < melody.length) {
      var end = start + 1;
      while (end < melody.length && melody[end].start - melody[end - 1].start <= ppq * 2) end++;
      var candidates = [], costs = [], back = [];
      for (var i = start; i < end; i++) {
        var pitch = melody[i].pitch + transpose;
        var pc = pyMod(pitch, 12);
        if (!byPc[pc]) pc = pyMod(pc + (directions[pc] ? 1 : -1), 12);
        var choices = byPc[pc], row = [], prevRow = [];
        for (var j = 0; j < choices.length; j++) {
          var key = choices[j], local = Math.abs(key - pitch);
          if (i === start) { row.push(local); prevRow.push(-1); continue; }
          var src = melody[i].pitch - melody[i - 1].pitch;
          var best = Infinity, index = -1;
          var previous = candidates[candidates.length - 1];
          for (var k = 0; k < previous.length; k++) {
            var dst = key - previous[k];
            var cost = costs[k] + local + 16 * Math.abs(dst - src) + (dst * src < 0 ? 160 : 0);
            if (cost < best) { best = cost; index = k; }
          }
          row.push(best); prevRow.push(index);
        }
        costs = row;
        candidates.push(choices);
        back.push(prevRow);
      }
      index = 0;
      for (i = 1; i < costs.length; i++) if (costs[i] < costs[index]) index = i;
      for (i = end - 1; i >= start; i--) {
        result.set(melody[i], candidates[i - start][index]);
        index = back[i - start][index];
      }
      start = end;
    }
    return result;
  }

  // ============================================================ 音高映射

  function fold(p, lo, hi) {
    while (p < lo) p += 12;
    while (p > hi) p -= 12;
    return p;
  }

  function pickTranspose(weighted, keyPcs, lo, hi) {
    var weights = new Map(), total = 0;
    (weighted || []).forEach(function (item) {
      weights.set(item[0], (weights.get(item[0]) || 0) + item[1]);
    });
    weights.forEach(function (weight) { total += weight; });
    var best = Infinity, bestT = 0;
    for (var t = -18; t <= 18; t++) {
      var loss = 0;
      weights.forEach(function (w, p) {
        var q = p + t;
        if (q < lo || q > hi || !keyPcs[pyMod(q, 12)]) loss += w;
      });
      var score = roundTo9(loss / (total || 1));
      if (score < best || (score === best && Math.abs(t) < Math.abs(bestT))) {
        best = score;
        bestT = t;
      }
    }
    return bestT;
  }

  function pickSnapDirections(melody, keys) {
    if (!melody || !melody.length || keys.length < 2) return {};
    var white = {}, black = [], offsets = [];
    keys.forEach(function (k) { white[pyMod(k, 12)] = true; });
    for (var pc = 0; pc < 12; pc++) {
      if (!white[pc]) black.push(pc);
      offsets.push(0);
    }
    if (!black.length) return {};
    // 每种相邻音级对只计算一次。两端最多各移半音，超过两半音的跳进不会压成同音。
    var pairs = new Map();
    for (var i = 1; i < melody.length; i++) {
      var a = pyMod(melody[i - 1], 12), b = pyMod(melody[i], 12);
      var delta = melody[i] - melody[i - 1];
      if (!delta || (white[a] && white[b])) continue;
      var interval = Math.max(-3, Math.min(3, delta));
      var id = (a * 12 + b) * 7 + interval;
      if (!pairs.has(id)) pairs.set(id, { a: a, b: b, interval: interval, count: 0 });
      pairs.get(id).count++;
    }
    var bestCost = Infinity, bestMask = 0;
    for (var mask = 0; mask < (1 << black.length); mask++) {
      for (i = 0; i < black.length; i++) offsets[black[i]] = (mask & (1 << i)) ? 1 : -1;
      var cost = 0;
      pairs.forEach(function (pair) {
        var change = offsets[pair.b] - offsets[pair.a];
        var mapped = pair.interval + change;
        cost += pair.count * (change * change + (!mapped ? 4 : 0) + (mapped * pair.interval < 0 ? 8 : 0));
      });
      if (cost < bestCost) { bestCost = cost; bestMask = mask; }
    }
    var result = {};
    for (i = 0; i < black.length; i++) result[black[i]] = !!(bestMask & (1 << i));
    return result;
  }

  function snap(p, keys, preferUp, bassPc) {
    var above = null, below = null;
    for (var i = 0; i < keys.length; i++) {
      if (keys[i] < p) below = keys[i];
      if (keys[i] > p) { above = keys[i]; break; }
    }
    if (above === null) return below === null ? keys[0] : below;
    return preferUp || below === null ? above : below;
  }

  // ============================================================ 节拍网格

  function beatUnitMs(bpm) {
    if (!(bpm > 0)) bpm = 120.0;
    return Math.max(1, pyRound(60000.0 / bpm));
  }

  function gridSafeBpm(bpm, maxRelErr) {
    if (maxRelErr === undefined) maxRelErr = 0.03;
    if (!(bpm > 0)) return 120.0;
    var cell = 60000.0 / bpm;
    if (Math.abs(cell - pyRound(cell)) < 1e-6) return bpm;

    var best = null;
    var i, cand, rel;
    for (i = 0; i < _BPM_DIVISORS.length; i++) {
      cand = _BPM_DIVISORS[i];
      rel = Math.abs(cand - bpm) / bpm;
      if (rel > maxRelErr) continue;
      if (best === null || rel < best.rel) best = { rel: rel, cand: cand };
    }
    if (best) return best.cand;
    var nearby = 60000 / Math.max(1, pyRound(cell));
    return Math.abs(nearby - bpm) / bpm <= maxRelErr ? nearby : bpm;
  }

  function snapBeatPosition(pos, subdivision) {
    if (subdivision === undefined || subdivision === null) subdivision = BEAT_SUBDIVISION;
    if (subdivision <= 0) return pos;
    return pyRound(pos * subdivision) / subdivision;
  }

  function beatToMs(pos, bpm) {
    return pyRound(pos * beatUnitMs(bpm));
  }

  function uniqSortedInts(values) {
    var seen = {};
    var out = [];
    for (var i = 0; i < values.length; i++) {
      var v = Math.trunc(values[i]);
      if (!seen[v]) { seen[v] = true; out.push(v); }
    }
    out.sort(function (a, b) { return a - b; });
    return out;
  }

  function gapGcd(times) {
    var g = 0;
    for (var i = 1; i < times.length; i++) g = gcd(g, times[i] - times[i - 1]);
    return g;
  }

  function gridCompatible(msValues, bpm) {
    if (!msValues || !msValues.length || !Number.isFinite(bpm) || bpm <= 0) return false;
    var cell = 60000 / bpm;
    if (cell < 2 || Math.abs(cell - pyRound(cell)) > 1e-6) return false;
    var times = uniqSortedInts(msValues);
    return times[0] >= 0 && (times.length === 1 || gapGcd(times) === pyRound(cell));
  }

  function tempoGrid(times) {
    if (times.length < 3 || gapGcd(times) >= 2) return times;
    var shortest = Infinity;
    for (var i = 1; i < times.length; i++) shortest = Math.min(shortest, times[i] - times[i - 1]);
    if (shortest <= 2) return times;
    var limit = Math.min(25, Math.max(2, Math.floor(shortest / 4)));
    var bestScore = Infinity, best = times;
    for (var cell = limit; cell > Math.max(1, Math.floor(limit * 2 / 3)); cell--) {
      var candidate = [times[0]], score = 0, prev = 0;
      for (i = 1; i < times.length; i++) {
        var offset = times[i] - times[0];
        var t = pyRound(offset / cell) * cell;
        var e = t - offset;
        score += (e - prev) * (e - prev) + e * e;
        candidate.push(times[0] + t);
        prev = e;
      }
      if (score < bestScore) { bestScore = score; best = candidate; }
    }
    return best;
  }

  // 恒速整段共用同一格长。变速按累计时间选网格。grid=0 只做毫秒取整。
  function timeBuckets(notes, tempo, grid, bpm) {
    var bySlot = new Map();
    notes.forEach(function (n) {
      var slot = grid ? pyRound(n.start / tempo.ppq / grid) : n.start;
      if (!bySlot.has(slot)) bySlot.set(slot, []);
      bySlot.get(slot).push(n);
    });
    var slots = Array.from(bySlot.keys()).sort(function (a, b) { return a - b; });
    var ticks = grid ? slots.map(function (s) { return s * grid * tempo.ppq; }) : slots;
    var beatMs = bpm ? 60000 / bpm : tempo.msPerBeat();
    var times = ticks.map(function (t) {
      return pyRound(bpm ? t / tempo.ppq * beatMs : tempo.toMs(t));
    });
    if (grid && slots.length > 1) {
      var segment = tempo.segment(ticks[0]);
      var next = tempo.segs[segment + 1];
      if (bpm || !next || ticks[ticks.length - 1] <= next[0]) {
        var stride = gapGcd(slots);
        var msPerBeat = bpm ? beatMs : tempo.segs[segment][2] / 1000;
        var step = stride * grid * msPerBeat;
        if (step >= 2) {
          var first = times[0];
          times = slots.map(function (s) { return first + (s - slots[0]) / stride * pyRound(step); });
        }
      } else {
        times = tempoGrid(times);
      }
    }
    var buckets = new Map();
    times.forEach(function (ms, i) {
      if (!buckets.has(ms)) buckets.set(ms, []);
      var group = buckets.get(ms);
      bySlot.get(slots[i]).forEach(function (n) { group.push(n); });
    });
    return { buckets: buckets, unitMs: gapGcd(times) || Math.max(1, pyRound(beatMs)) };
  }

  // ============================================================ 参数

  var DEFAULTS = {
    name: null,
    author: null,
    arranged: null,
    transcribed: null,
    bpm: null,
    bitsPerPage: 16,
    pitchLevel: 0,
    virtualNotes: false,
    encoding: 'utf-16',
    root: 60,
    transpose: 'auto',
    grid: 0.25,
    maxPoly: 0,
    ppq: 480,
    noteLen: 0.25,
    fileName: null
  };

  function normalizeOpts(o) {
    var r = {};
    for (var k in DEFAULTS) if (Object.prototype.hasOwnProperty.call(DEFAULTS, k)) r[k] = DEFAULTS[k];
    if (o) {
      for (var k2 in o) {
        if (Object.prototype.hasOwnProperty.call(o, k2) && o[k2] !== undefined) r[k2] = o[k2];
      }
    }
    if (r.bitsPerPage === null || r.bitsPerPage === undefined) r.bitsPerPage = 16;
    if (r.pitchLevel === null || r.pitchLevel === undefined) r.pitchLevel = 0;
    if (r.root === null || r.root === undefined) r.root = 60;
    if (r.ppq === null || r.ppq === undefined) r.ppq = 480;
    if (r.noteLen === null || r.noteLen === undefined) r.noteLen = 0.25;
    return r;
  }

  function baseNoExt(p) {
    if (!p) return 'output';
    var s = String(p).replace(/^.*[\\/]/, '');
    var dot = s.lastIndexOf('.');
    return dot > 0 ? s.slice(0, dot) : s;
  }

  // ============================================================ MIDI -> 光遇

  function priority(a, b) {
    return Number(b.melody) - Number(a.melody) || b.note.vel - a.note.vel || b.note.dur - a.note.dur;
  }

  function limitChord(chord, limit, keys, ppq) {
    if (!limit || chord.length <= limit) return chord;
    var lead = chord.filter(function (p) { return p.melody; }).sort(priority);
    if (lead.length >= limit) return lead.slice(0, limit);
    var bass = Math.min.apply(null, chord.map(function (p) { return keys[p.key]; }));
    var melody = lead.length ? keys[lead[0].key] : null;
    function salient(p) {
      var pitch = keys[p.key];
      var harmony = CONSONANT[pyMod(pitch - bass, 12)] ||
                    (melody !== null && CONSONANT[pyMod(pitch - melody, 12)]);
      return p.note.vel * 0.05 + Math.min(p.note.dur / ppq, 4) +
             (pitch === bass ? 3 : 0) + (harmony ? 2 : 0);
    }
    var accompaniment = chord.filter(function (p) { return !p.melody; });
    accompaniment.sort(function (a, b) { return salient(b) - salient(a); });
    return lead.concat(accompaniment.slice(0, limit - lead.length));
  }

  function midiToSky(midi, opts) {
    opts = normalizeOpts(opts);
    if (!Number.isInteger(opts.root) || opts.root < 0 || opts.root > 103)
      throw new Error('root 必须在 0..103 内，最高键不能超过 MIDI 127');
    if (opts.transpose !== 'auto' && opts.transpose !== 'none') throw new Error('transpose 必须是 auto 或 none');
    if (!Number.isInteger(opts.maxPoly) || opts.maxPoly < 0) throw new Error('maxPoly 必须是非负整数');
    if (!Number.isFinite(opts.grid) || opts.grid < 0) throw new Error('grid 必须是非负数');
    if (opts.bpm !== null && (!Number.isFinite(opts.bpm) || opts.bpm <= 0)) throw new Error('bpm 必须大于 0');
    if (!Number.isInteger(opts.pitchLevel) || opts.pitchLevel < 0 || opts.pitchLevel > 11)
      throw new Error('pitchLevel 必须在 0..11 内');

    var tempo = new TempoMap(midi.ppq, midi.tempos);
    var keys = buildKeys(opts.root, 15);
    var lo = keys[0], hi = keys[keys.length - 1];
    var keyIndex = {}, keyPcs = {};
    keys.forEach(function (key, i) { keyIndex[key] = i; keyPcs[pyMod(key, 12)] = true; });
    var notes = midi.notes.filter(function (n) { return n.dur >= 1; });
    if (!notes.length) return { notes: [], info: { error: '没有可用音符' } };

    var melody = selectMelody(notes, midi.ppq);
    var melodyIds = new Set(melody);
    var transpose = 0;
    if (opts.transpose === 'auto') {
      var weighted = notes.map(function (n) { return [n.pitch, melodyIds.has(n) ? 5 : 1]; });
      transpose = pickTranspose(weighted, keyPcs, lo, hi);
    }
    var pitches = melody.map(function (n) { return n.pitch + transpose; });
    var playable = pitches.filter(function (p) { return keyPcs[pyMod(p, 12)]; }).length;
    var directions = pickSnapDirections(pitches, keys);
    var targets = mapMelodyPath(melody, transpose, keys, midi.ppq, directions);
    var timeline = timeBuckets(notes, tempo, opts.grid, opts.bpm);

    var out = [], melodyKept = 0;
    var stat = { exact: 0, octave: 0, snapped: 0, merged: 0, dropped: 0 };
    timeline.buckets.forEach(function (group, ms) {
      // 先按实际毫秒和键索引合并，再分配复音名额。
      var seen = new Map();
      group.forEach(function (n) {
        var pitch = n.pitch + transpose, pc = pyMod(pitch, 12);
        var isMelody = melodyIds.has(n), target;
        if (isMelody) {
          target = targets.get(n);
        } else {
          target = fold(pitch, lo, hi);
          if (!keyPcs[pc]) target += directions[pc] ? 1 : -1;
        }
        var how = !keyPcs[pc] ? 'snapped' : (pitch === target ? 'exact' : 'octave');
        var pick = { note: n, key: keyIndex[target], how: how, melody: isMelody };
        var old = seen.get(pick.key);
        if (!old || priority(pick, old) < 0) seen.set(pick.key, pick);
      });

      stat.merged += group.length - seen.size;
      var kept = limitChord(Array.from(seen.values()), opts.maxPoly, keys, midi.ppq);
      stat.dropped += seen.size - kept.length;
      var chord = new Map();
      kept.forEach(function (pick) {
        stat[pick.how]++;
        if (pick.melody) melodyKept++;
        chord.set(pick.key, {
          time: ms, key: pick.key, layer: 1, srcPitch: pick.note.pitch, how: pick.how
        });
      });
      if (opts.virtualNotes) {
        kept.forEach(function (pick) {
          if (pick.how !== 'snapped') return;
          var pair = virtualPairFor(pick.note.pitch + transpose - lo);
          if (!pair) return;
          var missing = pair.slice(0, 2).filter(function (key) { return !chord.has(key); });
          if (opts.maxPoly && chord.size + missing.length > opts.maxPoly) return;
          missing.forEach(function (key) {
            chord.set(key, { time: ms, key: key, layer: 1, srcPitch: 0, how: 'virtual' });
          });
          stat.virtual = (stat.virtual || 0) + 1;
        });
      }
      Array.from(chord.keys()).sort(function (a, b) { return a - b; }).forEach(function (key) {
        out.push(chord.get(key));
      });
    });

    var bpm = timeline.unitMs > 1 ? 60000 / timeline.unitMs : (opts.bpm || 60000 / tempo.msPerBeat());
    var info = {
      transpose: transpose,
      bpm: bpm,
      timeUnitBeats: 1.0,
      unitMs: timeline.unitMs,
      range: [lo, hi],
      stat: stat,
      drums: midi.drums,
      src: notes.length,
      playability: 100.0 * playable / melody.length,
      melody: { total: melody.length, kept: melodyKept, rate: 100.0 * melodyKept / melody.length },
      pitchLevel: opts.pitchLevel,
      gridOk: gridCompatible(Array.from(timeline.buckets.keys()), bpm)
    };
    return { notes: out, info: info };
  }

  // ============================================================ 写谱面

  // Python 的 json.dumps(300.0) 输出 "300.0"，JS 的 JSON.stringify(300) 输出 "300"。
  // SkyStudio 读 bpm 时做的是数值解析，两者都能读；但我们要逐字节一致，
  // 而且带小数点更符合「这是浮点数」的语义。
  function pyFloatStr(v) {
    v = Number(v);
    if (!isFinite(v)) return '0.0';
    if (Number.isInteger(v) && Math.abs(v) < 1e16) return v.toFixed(1);
    var s = String(v);
    if (s.indexOf('.') < 0 && s.indexOf('e') < 0 && s.indexOf('E') < 0) s += '.0';
    return s;
  }

  function utf16le(s) {
    var out = new Uint8Array(2 + s.length * 2);
    out[0] = 0xFF;
    out[1] = 0xFE;
    for (var i = 0; i < s.length; i++) {
      var c = s.charCodeAt(i);
      out[2 + i * 2] = c & 0xFF;
      out[3 + i * 2] = (c >> 8) & 0xFF;
    }
    return out;
  }

  function utf8Bytes(s) {
    if (typeof TextEncoder !== 'undefined') return new TextEncoder().encode(s);
    var out = [];
    for (var i = 0; i < s.length; i++) {
      var c = s.charCodeAt(i);
      if (c < 0x80) out.push(c);
      else if (c < 0x800) out.push(0xC0 | (c >> 6), 0x80 | (c & 0x3F));
      else out.push(0xE0 | (c >> 12), 0x80 | ((c >> 6) & 0x3F), 0x80 | (c & 0x3F));
    }
    return new Uint8Array(out);
  }

  function utf8Sig(s) {
    var body = utf8Bytes(s);
    var out = new Uint8Array(body.length + 3);
    out[0] = 0xEF; out[1] = 0xBB; out[2] = 0xBF;
    out.set(body, 3);
    return out;
  }

  function writeSky(notes, opts, info) {
    opts = normalizeOpts(opts);
    var parts = [];
    for (var i = 0; i < notes.length; i++) {
      var s = notes[i];
      parts.push('{"time":' + Math.trunc(s.time) +
                 ',"key":' + JSON.stringify(keyId(s.key, s.layer || 1)) + '}');
    }

    var bpmOut = (info && info.bpm !== undefined && info.bpm !== null)
      ? Number(info.bpm)
      : Number(opts.bpm || 300);

    var name = opts.name ? String(opts.name) : baseNoExt(opts.fileName);

    // 键顺序必须与 core.py 的 meta 完全一致，否则字节不同。
    var meta = '{'
      + '"name":' + JSON.stringify(name) + ','
      + '"author":' + JSON.stringify(opts.author ? String(opts.author) : '') + ','
      + '"arrangedBy":' + JSON.stringify(opts.arranged ? String(opts.arranged) : '') + ','
      // transcribedBy 默认留空，与 core.py 保持一致。
      // 本工具接受任何标准 MIDI，默认署名某个转谱工具会造成事实性错误。
      + '"transcribedBy":' + JSON.stringify(opts.transcribed ? String(opts.transcribed) : '') + ','
      + '"permission":"",'
      + '"isComposed":true,'
      + '"bpm":' + pyFloatStr(bpmOut) + ','
      + '"bitsPerPage":' + Math.trunc(opts.bitsPerPage) + ','
      + '"pitchLevel":' + Math.trunc(opts.pitchLevel) + ','
      + '"isEncrypted":false,'
      + '"songNotes":[' + parts.join(',') + ']'
      + '}';

    var text = '[' + meta + ']';
    var enc = String(opts.encoding || 'utf-16').toLowerCase();
    var bytes;
    if (enc === 'utf-16' || enc === 'utf16' || enc === 'unicode') bytes = utf16le(text);
    else if (enc === 'utf-8-sig' || enc === 'utf8-sig') bytes = utf8Sig(text);
    else bytes = utf8Bytes(text);

    return { bytes: bytes, text: text };
  }

  // ============================================================ 读谱面（反向）

  function decodeText(bytes) {
    if (bytes.length >= 2 && bytes[0] === 0xFF && bytes[1] === 0xFE) {
      return new TextDecoder('utf-16le').decode(bytes.subarray(2));
    }
    if (bytes.length >= 2 && bytes[0] === 0xFE && bytes[1] === 0xFF) {
      return new TextDecoder('utf-16be').decode(bytes.subarray(2));
    }
    if (bytes.length >= 3 && bytes[0] === 0xEF && bytes[1] === 0xBB && bytes[2] === 0xBF) {
      return new TextDecoder('utf-8').decode(bytes.subarray(3));
    }
    try {
      return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
    } catch (e) {
      try {
        return new TextDecoder('gb18030').decode(bytes);
      } catch (e2) {
        return new TextDecoder('utf-8').decode(bytes);
      }
    }
  }

  var SKYR_KEY_RE = /^(?:[0-9])?Key([0-9]+)$/;

  function readSky(input) {
    var bytes = toU8(input);
    var text = decodeText(bytes);
    var data;
    try {
      data = JSON.parse(text);
    } catch (e) {
      throw new Error('无法解析该琴谱文件（编码或 JSON 格式不支持）');
    }
    if (!data || typeof data !== 'object') throw new Error('无法解析该琴谱文件（编码或 JSON 格式不支持）');
    if (!Array.isArray(data)) data = [data];

    var songs = [];
    for (var i = 0; i < data.length; i++) {
      var s = data[i] || {};
      var rec = {
        name: s.name || '',
        author: s.author || '',
        bpm: Number(s.bpm === undefined ? 300 : s.bpm),
        bitsPerPage: s.bitsPerPage === undefined ? 16 : s.bitsPerPage,
        pitchLevel: s.pitchLevel === undefined ? 0 : s.pitchLevel,
        notes: []
      };
      if (!Number.isFinite(rec.bpm) || rec.bpm <= 0) throw new Error('琴谱 bpm 必须大于 0');
      var sn = s.songNotes || [];
      for (var j = 0; j < sn.length; j++) {
        var k = String(sn[j].key);
        var mm = SKYR_KEY_RE.exec(k);
        var idx = mm ? parseInt(mm[1], 10) : parseInt(k, 10);
        rec.notes.push([Math.trunc(sn[j].time), 1, idx]);
      }
      rec.notes.sort(function (a, b) {
        return (a[0] - b[0]) || (a[1] - b[1]) || (a[2] - b[2]);
      });
      songs.push(rec);
    }
    return songs;
  }

  function writeMidiFile(events, ppq, program, tempoUs) {
    if (program === undefined || program === null) program = 0;
    if (tempoUs === undefined || tempoUs === null) tempoUs = 500000;

    var ev = events.slice().sort(function (a, b) { return (a[0] - b[0]) || (a[1] - b[1]); });
    var track = [];
    pushBytes(track, writeVarlen(0));
    pushBytes(track, [0xFF, 0x51, 0x03,
                      (tempoUs >> 16) & 0xFF, (tempoUs >> 8) & 0xFF, tempoUs & 0xFF]);
    pushBytes(track, writeVarlen(0));
    pushBytes(track, [0xC0, program & 0x7F]);

    var last = 0;
    for (var i = 0; i < ev.length; i++) {
      var tick = ev[i][0], status = ev[i][1], d1 = ev[i][2], d2 = ev[i][3];
      if (tick < last) tick = last;
      pushBytes(track, writeVarlen(tick - last));
      pushBytes(track, [status, d1 & 0x7F, d2 & 0x7F]);
      last = tick;
    }
    pushBytes(track, writeVarlen(0));
    pushBytes(track, [0xFF, 0x2F, 0x00]);

    var out = [];
    pushBytes(out, [0x4D, 0x54, 0x68, 0x64]);
    pushBytes(out, [0x00, 0x00, 0x00, 0x06]);
    pushBytes(out, [0x00, 0x00, 0x00, 0x01]);
    pushBytes(out, [(ppq >> 8) & 0xFF, ppq & 0xFF]);
    pushBytes(out, [0x4D, 0x54, 0x72, 0x6B]);
    var len = track.length;
    pushBytes(out, [(len >>> 24) & 0xFF, (len >>> 16) & 0xFF, (len >>> 8) & 0xFF, len & 0xFF]);
    pushBytes(out, track);
    return new Uint8Array(out);
  }

  function skyToMidi(songs, opts) {
    opts = normalizeOpts(opts);
    if (!songs || !songs.length) throw new Error('琴谱里没有任何曲目');
    var song = songs[0];
    var keys = buildKeys(opts.root, 15);
    var bpm = song.bpm || 300;
    var ppq = opts.ppq;
    if (!Number.isInteger(opts.root) || opts.root < 0 || opts.root > 103 ||
        !Number.isInteger(ppq) || ppq < 1 || ppq > 32767) throw new Error('root 应在 0..103 内，ppq 应在 1..32767 内');
    if (!Number.isFinite(opts.noteLen) || opts.noteLen <= 0) throw new Error('noteLen 必须大于 0');
    var tempoUs = Math.min(0xFFFFFF, Math.max(1, pyRound(60000000 / bpm)));
    var msPerBeat = tempoUs / 1000;
    var ev = [];
    for (var i = 0; i < song.notes.length; i++) {
      var ms = song.notes[i][0], layer = song.notes[i][1], idx = song.notes[i][2];
      if (idx < 0 || idx >= keys.length) continue;
      var pitch = keys[idx];
      var tick = pyRound(ms / msPerBeat * ppq);
      var dur = Math.max(1, pyRound(ppq * opts.noteLen));
      var ch = layer === 1 ? 0 : 1;
      ev.push([tick, 0x90 | ch, pitch, 100]);
      ev.push([tick + dur, 0x80 | ch, pitch, 64]);
    }
    return writeMidiFile(ev, ppq, 0, tempoUs);
  }

  // ============================================================ 格式自检

  function skyrParse(input) {
    var bytes = toU8(input);
    var enc, text;
    if (bytes.length >= 2 && bytes[0] === 0xFF && bytes[1] === 0xFE) {
      enc = 'UTF-16LE(BOM)';
      text = new TextDecoder('utf-16le').decode(bytes.subarray(2));
    } else if (bytes.length >= 2 && bytes[0] === 0xFE && bytes[1] === 0xFF) {
      enc = 'UTF-16BE(BOM)';
      text = new TextDecoder('utf-16be').decode(bytes.subarray(2));
    } else if (bytes.length >= 3 && bytes[0] === 0xEF && bytes[1] === 0xBB && bytes[2] === 0xBF) {
      enc = 'UTF-8(BOM)';
      text = new TextDecoder('utf-8').decode(bytes.subarray(3));
    } else {
      enc = 'UTF-8';
      text = new TextDecoder('utf-8').decode(bytes);
    }

    var root;
    try {
      root = JSON.parse(text);
    } catch (e) {
      throw new Error('顶层必须是 JSON 数组');
    }
    if (!Array.isArray(root) || !root.length) throw new Error('顶层必须是 JSON 数组');
    var song = root[0];
    if (song.isEncrypted) throw new Error('乐谱被标记为加密，APP 会拒绝播放');
    var notes = song.songNotes;
    if (!notes || !notes.length || typeof notes[0] !== 'object') {
      throw new Error('songNotes 为空或格式不符');
    }

    var events = [];
    var first = notes[0];
    var ft = Math.trunc(first.time === undefined ? 0 : first.time);
    if (ft > 0) events.push([ft, []]);
    var m = SKYR_KEY_RE.exec(String(first.key));
    if (!m) throw new Error('无法识别按键: ' + first.key);
    events.push([0, [parseInt(m[1], 10)]]);

    var prevT = ft;
    for (var i = 1; i < notes.length; i++) {
      var cur = notes[i];
      var ct = Math.trunc(cur.time === undefined ? 0 : cur.time);
      var m2 = SKYR_KEY_RE.exec(String(cur.key));
      if (!m2) throw new Error('无法识别按键: ' + cur.key);
      var k = parseInt(m2[1], 10);
      if (ct === prevT) {
        events[events.length - 1][1].push(k);
      } else {
        events.push([Math.max(0, ct - prevT), [k]]);
      }
      prevT = ct;
    }

    var poly = 0;
    var used = {};
    var duration = 0;
    for (i = 0; i < events.length; i++) {
      if (events[i][1].length > poly) poly = events[i][1].length;
      duration += events[i][0];
      for (var j = 0; j < events[i][1].length; j++) used[events[i][1][j]] = true;
    }

    return {
      name: song.name || '',
      encoding: enc,
      noteCount: notes.length,
      eventCount: events.length,
      polyphony: poly,
      durationMs: duration,
      keysUsed: Object.keys(used).map(Number).sort(function (a, b) { return a - b; })
    };
  }

  // ============================================================ 简谱预览

  // Python 的 "%.2f" 用的是「对 double 的精确值做四舍六入五成双」。
  // 而 toFixed 是「五入」，0.125 -> toFixed(2) = "0.13"，Python 给 "0.12"。
  // 时间点都是整数毫秒除以 1000，第三位小数撞上 5 的概率不低，所以这里
  // 用 BigInt 做精确十进制展开，保证与 Python 逐字符一致。
  function exactDecimalParts(x) {
    var neg = x < 0;
    x = Math.abs(x);
    if (x === 0) return { neg: false, digits: BigInt(0), exp10: 0 };
    var dv = new DataView(new ArrayBuffer(8));
    dv.setFloat64(0, x);
    var hi = dv.getUint32(0), lo = dv.getUint32(4);
    var e = (hi >>> 20) & 0x7FF;
    var mant = (BigInt(hi & 0xFFFFF) << BigInt(32)) | BigInt(lo);
    var exp2;
    if (e === 0) {
      exp2 = -1074;
    } else {
      mant = mant | (BigInt(1) << BigInt(52));
      exp2 = e - 1075;
    }
    if (exp2 >= 0) {
      return { neg: neg, digits: mant << BigInt(exp2), exp10: 0 };
    }
    var k = -exp2;
    var p5 = BigInt(1);
    for (var i = 0; i < k; i++) p5 *= BigInt(5);
    return { neg: neg, digits: mant * p5, exp10: -k };
  }

  function pyFixed(x, digits) {
    if (!isFinite(x)) return String(x);
    var p = exactDecimalParts(x);
    var d = p.digits;
    var e = p.exp10 + digits;
    var q;
    if (e >= 0) {
      var mul = BigInt(1);
      for (var i = 0; i < e; i++) mul *= BigInt(10);
      q = d * mul;
    } else {
      var div = BigInt(1);
      for (var j = 0; j < -e; j++) div *= BigInt(10);
      var quo = d / div;
      var rem = d % div;
      var twice = rem * BigInt(2);
      if (twice > div) quo += BigInt(1);
      else if (twice === div) { if (quo % BigInt(2) !== BigInt(0)) quo += BigInt(1); }
      q = quo;
    }
    var s = q.toString();
    while (s.length <= digits) s = '0' + s;
    var ip = s.slice(0, s.length - digits);
    var fp = digits > 0 ? '.' + s.slice(s.length - digits) : '';
    return (p.neg ? '-' : '') + ip + fp;
  }

  function padLeft(s, w) { while (s.length < w) s = ' ' + s; return s; }
  function padRight(s, w) { while (s.length < w) s = s + ' '; return s; }

  function preview(notes) {
    if (!notes || !notes.length) return '（空）';
    var t0 = notes[0].time;
    var cur = null;
    var row = [];
    var outRows = [];

    function flush(r) {
      if (!r.length) return '';
      var t = (r[0].time - t0) / 1000.0;
      var names = [];
      for (var i = 0; i < r.length; i++) names.push(DEGREE_NAMES[r[i].key]);
      var nm = names.join(' ');
      if (r.length > 1) nm = '[' + nm + ']';
      return padLeft(pyFixed(t, 2), 6) + 's ' + padRight(nm, 4);
    }

    for (var i = 0; i < notes.length; i++) {
      var s = notes[i];
      if (cur === null || s.time !== cur) {
        if (row.length) outRows.push(flush(row));
        row = [s];
        cur = s.time;
      } else {
        row.push(s);
      }
    }
    if (row.length) outRows.push(flush(row));

    var lines = [];
    var buf = '';
    for (i = 0; i < outRows.length; i++) {
      var cell = outRows[i];
      if (buf.length + cell.length > 76) {
        lines.push(buf);
        buf = '';
      }
      buf += cell + '  ';
    }
    if (buf.trim()) lines.push(buf);
    return lines.join('\n');
  }

  // ============================================================ 一步到位

  function convert(input, opts) {
    opts = normalizeOpts(opts);
    var midi = readMidi(input);
    var r = midiToSky(midi, opts);
    if (!r.notes.length) {
      throw new Error((r.info && r.info.error) ? r.info.error : '没有可输出的音符');
    }
    var w = writeSky(r.notes, opts, r.info);
    return {
      bytes: w.bytes,
      text: w.text,
      notes: r.notes,
      info: r.info,
      fileName: baseNoExt(opts.fileName) + '.txt'
    };
  }

  return {
    VERSION: VERSION,
    DEFAULTS: DEFAULTS,
    MAJOR_STEPS: MAJOR_STEPS,
    DEGREE_NAMES: DEGREE_NAMES,
    BEAT_SUBDIVISION: BEAT_SUBDIVISION,
    buildKeys: buildKeys,
    keyId: keyId,
    readMidi: readMidi,
    midiToSky: midiToSky,
    writeSky: writeSky,
    convert: convert,
    readSky: readSky,
    skyToMidi: skyToMidi,
    writeMidiFile: writeMidiFile,
    skyrParse: skyrParse,
    preview: preview,
    gridCompatible: gridCompatible,
    gridSafeBpm: gridSafeBpm,
    beatUnitMs: beatUnitMs,
    pickTranspose: pickTranspose,
    pickSnapDirections: pickSnapDirections,
    snap: snap,
    fold: fold,
    pyRound: pyRound,
    pyMod: pyMod,
    pyFixed: pyFixed,
    pyFloatStr: pyFloatStr,
    utf16le: utf16le
  };
});
