/*!
 * sky-render 的单元测试
 * ======================
 *
 * 只测纯计算部分（buildGrid / plan）—— 那部分不碰 canvas，能在 Node 里跑。
 * 真正画图的 drawPage 需要浏览器，由 web/tests/browser.test.js 覆盖
 * （跑法见 README）。
 *
 * 布局数值必须和 Python 版 muscriptor2sky/render.py 一致，
 * 否则同一个谱面在网页版和命令行版会排得不一样。
 */

const test = require('node:test');
const assert = require('node:assert');
const path = require('path');

const R = require(path.join(__dirname, '..', 'sky-render.js'));

function song(notes, bpm, name) {
  return {
    name: name || 't',
    author: '',
    bpm: bpm === undefined ? 300 : bpm,
    bitsPerPage: 16,
    pitchLevel: 0,
    notes: notes
  };
}

function n(time, key) { return [time, 1, key]; }

function series(count, stepMs) {
  const out = [];
  for (let i = 0; i < count; i++) out.push(n(i * stepMs, i % 15));
  return out;
}

// ------------------------------------------------------------ 网格

test('gcd / gcdList', () => {
  assert.strictEqual(R.gcd(12, 18), 6);
  assert.strictEqual(R.gcd(0, 7), 7);
  assert.strictEqual(R.gcd(-8, 12), 4);
  assert.strictEqual(R.gcdList([188, 376, 564]), 188);
  assert.strictEqual(R.gcdList([]), 0);
});

test('pyRound 是 half-to-even，和 Python round() 一致', () => {
  assert.strictEqual(R.pyRound(0.5), 0);
  assert.strictEqual(R.pyRound(1.5), 2);
  assert.strictEqual(R.pyRound(2.5), 2);
  assert.strictEqual(R.pyRound(3.5), 4);
  assert.strictEqual(R.pyRound(2.4), 2);
  assert.strictEqual(R.pyRound(2.6), 3);
});

test('最小格取时间戳整数 gcd，不走 60000/bpm 浮点', () => {
  // 元数据可能是近似值，优先使用已有的整数时间差。
  const bpm = 319;
  const g = R.buildGrid(song(series(40, 188), bpm));
  assert.strictEqual(g.cellMs, 188);
  assert.strictEqual(g.cellsPerBeat, 1);
  assert.strictEqual(g.totalCols, 40);
});

test('检测十六分音符', () => {
  const g = R.buildGrid(song(series(16, 50), 300));   // 一拍 200ms，1/4 拍 = 50ms
  assert.strictEqual(g.cellMs, 50);
  assert.strictEqual(g.cellsPerBeat, 4);
});

test('同一时间点的多个音落在同一列', () => {
  const g = R.buildGrid(song([n(0, 0), n(0, 4), n(0, 8), n(400, 2)], 300));
  assert.strictEqual(g.totalCols, 2);
  assert.deepStrictEqual(g.columns[0], [0, 4, 8]);
  assert.deepStrictEqual(g.columns[1], [2]);
  assert.strictEqual(g.maxChord, 3);
});

test('同列同键去重', () => {
  const g = R.buildGrid(song([n(0, 5), n(0, 5), n(0, 5)], 300));
  assert.deepStrictEqual(g.columns[0], [5]);
  assert.strictEqual(g.maxChord, 1);
});

test('空谱面抛错', () => {
  assert.throws(() => R.buildGrid(song([])), /音符/);
});

test('时长按首尾差算', () => {
  const g = R.buildGrid(song([n(1000, 0), n(5000, 1)], 300));
  assert.strictEqual(g.durationMs, 4000);
});

test('病态细分被收紧到 1/16 拍', () => {
  const g = R.buildGrid(song(series(20, 7), 120));   // 一拍 500ms，1/16 = 31.25ms
  assert.ok(g.cellMs >= 500 / 16);
});

test('细网格压缩空列，不能合并不同时间的音', () => {
  const g = R.buildGrid(song([n(0, 0), n(150, 1), n(175, 2), n(325, 3), n(475, 4)], 2400));
  assert.equal(g.cellMs, 150);
  assert.equal(g.totalCols, 5);
  assert.equal(Object.keys(g.columns).length, 5);
});

// ------------------------------------------------------------ 版式

test('两种谱默认每行 8 格，超长曲仍是一张，绘制分段连续', () => {
  for (const mode of ['keys', 'numbers']) {
    assert.equal(R.defaultColsPerRow(mode), 8);
    const P = R.plan(song(series(4801, 400), 300), { mode });
    assert.equal(P.pageCount, 1);
    assert.equal(P.colsPerRow, 8);
    assert.equal(P.totalRows, 601);
    const strips = [...R.pageStrips(P, 0)];
    assert.ok(strips.length > 1);
    let rows = 0, pixels = 0;
    for (const strip of strips) {
      assert.equal(strip.startRow, rows);
      assert.ok(strip.height > 0 && strip.height < 1500);
      pixels += strip.height;
      rows = strip.stopRow;
    }
    assert.equal(pixels, P.height);
    assert.equal(rows, P.totalRows);
    assert.equal(strips.filter(s => s.first).length, 1);
    assert.equal(strips.filter(s => s.last).length, 1);
  }
});

test('plan 尺寸与 Python 版一致（键位谱 scale=1）', () => {
  const P = R.plan(song(series(400, 400), 300),
                   { mode: 'keys', scale: 1, maxRows: 6, colsPerRow: 16 });
  assert.strictEqual(P.width, 1006);
  assert.strictEqual(P.height, 374);
  assert.strictEqual(P.pageCount, 5);
});

test('plan 尺寸与 Python 版一致（数字谱 scale=1）', () => {
  const P = R.plan(song(series(400, 400), 300),
                   { mode: 'numbers', scale: 1, maxRows: 6, colsPerRow: 16 });
  assert.strictEqual(P.width, 642);
  assert.strictEqual(P.height, 322);
  assert.strictEqual(P.pageCount, 5);
});

test('plan 尺寸与 Python 版一致（键位谱 scale=2）', () => {
  const P = R.plan(song(series(400, 400), 300),
                   { mode: 'keys', scale: 2, maxRows: 6, colsPerRow: 16 });
  assert.strictEqual(P.width, 2012);
  assert.strictEqual(P.height, 748);
});

test('缩放线性影响尺寸', () => {
  const a = R.plan(song(series(8, 400), 300), { scale: 1 });
  const b = R.plan(song(series(8, 400), 300), { scale: 2 });
  assert.ok(b.width > a.width);
  assert.ok(b.height > a.height);
});

test('每页高度只按本页行算，不是整首', () => {
  const s = song(series(400, 400), 300);
  const one = R.plan(s, { maxRows: 1, scale: 1 });
  const many = R.plan(s, { maxRows: 20, scale: 1 });
  assert.ok(one.pageCount > 1);
  assert.ok(many.pages[many.pageCount - 1].height < many.height);
  assert.equal(many.pages[0].height, many.height);
  assert.ok(one.height < many.height, '每页 1 行应比每页 20 行矮');
});

test('拆页后总容量覆盖全部列，不丢音', () => {
  const s = song(series(200, 400), 300);
  const P = R.plan(s, { maxRows: 3, scale: 1 });
  const capacity = P.pageCount * P.rowsPerPage * P.colsPerRow;
  assert.ok(capacity >= P.totalCols);
});

test('数字谱行高按每行实际复音算', () => {
  // 第一行有一个 5 音和弦，其余全是单音
  const notes = [];
  for (let k = 0; k < 5; k++) notes.push(n(0, k));
  for (let i = 1; i < 64; i++) notes.push(n(i * 400, i % 15));
  const P = R.plan(song(notes, 300), { mode: 'numbers', scale: 1, colsPerRow: 16 });
  const tall = P.rowHeights[0];
  const short = P.rowHeights[1];
  assert.ok(tall > short, '有大和弦的那行应该更高');
});

test('关掉 meta 后图变矮', () => {
  const s = song(series(8, 400), 300);
  const full = R.plan(s, { meta: true, legend: true, scale: 1 });
  const bare = R.plan(s, { meta: false, legend: false, scale: 1 });
  assert.ok(bare.height < full.height);
  assert.strictEqual(bare.width, full.width);
});

test('单音谱面是最小边界', () => {
  const P = R.plan(song([n(0, 0)], 300), { scale: 1 });
  assert.ok(P.width > 0);
  assert.ok(P.height > 0);
  assert.strictEqual(P.pageCount, 1);
});

test('15 键全按不崩', () => {
  const notes = [];
  for (let k = 0; k < 15; k++) notes.push(n(0, k));
  const P = R.plan(song(notes, 300), { mode: 'numbers', scale: 1 });
  assert.strictEqual(P.pageCount, 1);
  assert.strictEqual(P.grid.maxChord, 15);
});

test('normalizeOpts 给默认值', () => {
  const o = R.normalizeOpts();
  assert.strictEqual(o.mode, 'keys');
  assert.strictEqual(o.scale, 2);
  assert.strictEqual(o.light, false);
  assert.strictEqual(o.beatsPerBar, null);
  assert.strictEqual(o.legend, true);
});

test('normalizeOpts 拒绝非法 mode', () => {
  assert.strictEqual(R.normalizeOpts({ mode: 'xxx' }).mode, 'keys');
  assert.strictEqual(R.normalizeOpts({ mode: 'numbers' }).mode, 'numbers');
});

// ------------------------------------------------------------ 格式化

test('fmtNum 去掉多余小数', () => {
  assert.strictEqual(R.fmtNum(300), '300');
  assert.strictEqual(R.fmtNum(300.0), '300');
  assert.strictEqual(R.fmtNum(319.148936), '319.15');
});

test('fmtDuration', () => {
  assert.strictEqual(R.fmtDuration(0), '0:00');
  assert.strictEqual(R.fmtDuration(65000), '1:05');
  assert.strictEqual(R.fmtDuration(318284), '5:18');
});

// ------------------------------------------------------------ 浏览器专属

test('renderSong 在没有 document 时报错，而不是静默失败', () => {
  assert.throws(() => R.renderSong(song(series(4, 400), 300), {}), /浏览器/);
});

test('数字谱分行，单独出现的和弦对齐下行，键位谱继续共用一格', () => {
  const sheet = song([[0,1,0],[188,2,2],[188,2,4],[375,1,1]], 320);
  const P = R.plan(sheet, {mode:'numbers', meta:false, barNumbers:false});
  assert.equal(P.grid.cellMs, 187.5);
  assert.deepStrictEqual(P.grid.parts[1], [[], [4, 2]]);
  const labels = {};
  const ctx = {fillText: (text, x, y) => { labels[text] = y; },
               fillRect(){}, strokeRect(){}, save(){}, restore(){}};
  R.drawPage({getContext: () => ctx}, sheet, P, 0);
  assert.equal(labels['旋律'], labels['1']);
  assert.equal(labels['和弦'], labels['5']);
  assert.ok(labels['1'] < labels['5'] && labels['5'] < labels['3']);
  const keys = R.plan(sheet, {mode:'keys'});
  assert.deepStrictEqual(keys.grid.columns[1], [2,4]);
  assert.equal(keys.chordOffsets.length, 0);
});

test('渲染器与 WASM 同版本', () => {
  assert.equal(R.VERSION, require('../sky-core.js').VERSION);
});

test('新页面绕过旧 SW 的无版本脚本缓存，离线包包含相同的脚本地址', () => {
  const fs = require('node:fs');
  const vm = require('node:vm');
  const read = file => fs.readFileSync(path.join(__dirname, '..', file), 'utf8');
  const sw = { self: { addEventListener() {} } };
  vm.runInNewContext(read('sw.js'), sw);

  // 1.7.0 的 SW 用完整 URL 匹配缓存，旧 sky-render.js 没有 pagePng。
  const base = new URL('https://example.org/muscriptor2sky/');
  const scripts = Array.from(read('index.html').matchAll(/<script src="([^"]+)"/g),
                             match => new URL(match[1], base).href);
  const offline = sw.PRECACHE.map(file => new URL(file, base).href);
  assert.equal(sw.CACHE_VERSION.split('-')[0], R.VERSION);
  for (const file of ['sky-core.js', 'sky-render.js']) {
    const legacy = new URL(file, base).href;
    const current = legacy + '?v=' + sw.CACHE_VERSION;
    assert.ok(!scripts.includes(legacy), legacy);
    assert.ok(scripts.includes(current), current);
    assert.ok(offline.includes(current), current);
  }
});

test('图片标明起始速度或强制恒速，只有 TXT 时不把格速当成 BPM', () => {
  const sheet = song(series(16, 221), 60000 / 17);
  function header(tempo) {
    const labels = [];
    const ctx = {
      fillText: text => labels.push(text), measureText: () => ({ width: 1 }),
      fillRect(){}, strokeRect(){}, save(){}, restore(){}
    };
    R.drawPage({ getContext: () => ctx }, sheet, R.plan(sheet, { tempo }), 0);
    return labels[1];
  }
  assert.match(header({ initial: 138.16894, min: 112.79, max: 158.64 }), /起始 138.17 BPM（变速）/);
  assert.match(header({ initial: 120, min: 120, max: 120, forced: true }), /恒速 120 BPM/);
  const near = header({ initial: 97.99998, min: 97.99982, max: 97.99998 });
  assert.match(near, /98 BPM/);
  assert.doesNotMatch(near, /变速/);
  assert.doesNotMatch(header(), /BPM|3529/);
});

test('隐藏元数据时仍绘制图例，分页分段只在首段绘制', () => {
  const sheet = song(series(256, 250));
  const plan = R.plan(sheet, {meta:false,legend:true,barNumbers:false});
  const labels = [];
  const ctx = { fillText: text => labels.push(text), fillRect(){}, strokeRect(){}, save(){}, restore(){} };
  const canvas = {getContext: () => ctx};
  for (const strip of R.pageStrips(plan, 0)) R.drawPage(canvas, sheet, plan, 0, strip);
  assert.equal(labels.length, 15);
});

test('MIDI 十六分音符每 16 格一小节，跨行保留小节号和变拍位置', () => {
  const S = require('../sky-core.js');
  const events = Array.from({ length: 33 }, (_, i) =>
    [[120*i,144,60,100], [120*i+50,128,60,0]]).flat();
  const raw = S.writeMidiFile(events, 480, 0, 500000);
  const result = S.convert(raw,{includeRhythm:true});
  const sheet = S.readSky(result.bytes)[0];
  assert.equal(sheet.bpm, 480);
  const rhythm = result.info.rhythm;
  const p = R.plan(sheet, { rhythm, maxRows: 2 });
  assert.equal(p.barCols, 16);
  assert.deepEqual(p.barNumbers, [1,1,2,2,3]);
  assert.deepEqual(p.grid.bars, [[0,1],[16,2],[32,3]]);
  const labels = [];
  const ctx = {
    measureText: t => ({width: t.length * 8}), save(){}, restore(){}, fillRect(){}, strokeRect(){},
    fillText(t){if (t.startsWith('[')) labels.push(t);}};
  for (let i = 0; i < p.pageCount; i++) R.drawPage({getContext:()=>ctx}, sheet, p, i);
  assert.deepEqual(labels, ['[1]','[1]','[2]','[2]','[3]']);
  rhythm.meters = [[0,3,4],[3,6,8]];
  assert.deepEqual(R.plan(sheet, {rhythm}).grid.bars, [[0,1],[12,2],[24,3]]);
  assert.deepEqual(R.plan(sheet, {rhythm,beatsPerBar:4}).barNumbers, p.barNumbers);
});

test('3/4 拍自动模式重复标准化无副作用，显式 4 拍才覆盖', () => {
  const s = song(series(17,500),120);
  const opts = {rhythm:{beats:Array.from({length:17},(_,i)=>i),meters:[[0,3,4]]}};
  const a=R.plan(s,opts), b=R.plan(s,R.normalizeOpts(opts)), c=R.plan(s,a.opts);
  assert.deepEqual(a.grid.bars,[[0,1],[3,2],[6,3],[9,4],[12,5],[15,6]]);
  assert.deepEqual(b.grid.bars,a.grid.bars);
  assert.deepEqual(c.grid.bars,a.grid.bars);
  assert.deepEqual(R.plan(s,{...opts,beatsPerBar:4}).grid.bars,[[0,1],[4,2],[8,3],[12,4],[16,5]]);
});
