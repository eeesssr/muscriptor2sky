const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const os = require('os');

const CHROME = process.env.CHROME_PATH || 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const WEB_DIR = path.resolve(__dirname, '..');
const MIDI = path.resolve(__dirname, '..', '..', 'examples', 'flower-dance', 'input.mid');
const DL = path.join(os.tmpdir(), 'sky-dl-' + Date.now());
fs.mkdirSync(DL, { recursive: true });

function sleep(ms) { return new Promise(function (r) { setTimeout(r, ms); }); }

(async function () {
  const userDir = path.join(os.tmpdir(), 'sky-e2e-' + Date.now());
  const proc = spawn(CHROME, [
    '--headless=new', '--disable-gpu',
    '--remote-debugging-port=9335',
    '--user-data-dir=' + userDir,
    'about:blank'
  ], { stdio: 'ignore' });

  let ok = null;
  for (let i = 0; i < 60; i++) {
    await sleep(300);
    try { ok = await (await fetch('http://127.0.0.1:9335/json/version')).json(); break; } catch (e) {}
  }
  if (!ok) { console.log('NO CDP'); proc.kill(); process.exit(1); }

  const targets = await (await fetch('http://127.0.0.1:9335/json/list')).json();
  const page = targets.find(function (t) { return t.type === 'page'; });
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise(function (r) { ws.onopen = r; });

  let id = 0;
  const pending = new Map();
  const errs = [];
  ws.onmessage = function (ev) {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
    else if (m.method === 'Runtime.exceptionThrown') errs.push(JSON.stringify(m.params).slice(0, 300));
  };
  function send(method, params) {
    return new Promise(function (res) {
      const myId = ++id;
      pending.set(myId, res);
      ws.send(JSON.stringify({ id: myId, method: method, params: params || {} }));
    });
  }
  async function ev(expr) {
    const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.result && r.result.exceptionDetails) return 'EXC: ' + JSON.stringify(r.result.exceptionDetails).slice(0, 300);
    return r.result && r.result.result ? r.result.result.value : undefined;
  }

  await send('Page.enable');
  await send('Runtime.enable');
  await send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: DL, eventsEnabled: true });

  const url = process.env.M2SKY_TEST_URL ||
    require('url').pathToFileURL(process.env.M2SKY_TEST_HTML || path.join(WEB_DIR, 'index.html')).href;
  await send('Page.navigate', { url: url });
  await sleep(2200);

  await ev(`(() => {
    window.timelineCalls = 0;
    const get = SkyCore.readRhythm;
    SkyCore.readRhythm = function(...args) { ++window.timelineCalls; return get(...args); };
  })()`);
  // ---- 走真实 UI 流程：注入文件 -> 点转换
  const hex = fs.readFileSync(MIDI).toString('hex');
  await ev('(function(){var hex="' + hex + '";var n=hex.length/2;var u8=new Uint8Array(n);for(var i=0;i<n;i++)u8[i]=parseInt(hex.substr(i*2,2),16);' +
          'var dt=new DataTransfer();dt.items.add(new File([u8],"flower-dance.mid",{type:"audio/midi"}));' +
          'var inp=document.getElementById("file-input");inp.files=dt.files;inp.dispatchEvent(new Event("change",{bubbles:true}));return "ok";})()');
  await sleep(800);
  console.log('after file select, actions hidden =', await ev('document.getElementById("actions").hidden'));

  async function checkFlowerDanceTempo(label, value, showRange) {
    await ev('document.getElementById("convert-btn").click()');
    for (let i = 0; i < 40; i++) {
      await sleep(300);
      if (await ev('!document.getElementById("convert-btn").disabled')) break;
    }
    const result = await ev(`(() => {
      if (document.getElementById('result').hidden) return null;
      const stats = Object.fromEntries(Array.from(document.querySelectorAll('#stats .stat'), card => [
        card.querySelector('.stat-label').textContent, card.querySelector('.stat-value').textContent
      ]));
      return { stats, detail: document.getElementById('detail-line').textContent };
    })()`);
    if (!result || !result.stats || result.stats[label] !== value ||
        result.detail.includes('76.36–106.17 BPM') !== showRange) {
      console.error('FAIL: Flower Dance 速度显示错误', label, value, result);
      process.exitCode = 1;
    }
  }

  // 让下载的曲名与 Python 示例一致，再逐字节比对。
  await ev('document.getElementById("opt-name").value = "DJ OKAWARI - Flower Dance"');
  await checkFlowerDanceTempo('起始 BPM（变速）', '80.48', true);

  await ev('document.getElementById("download-btn").click()');
  const reference = fs.readFileSync(path.join(path.dirname(MIDI), 'output.txt'));
  const downloaded = path.join(DL, 'flower-dance.txt');
  for (let i = 0; i < 50 && !fs.existsSync(downloaded); i++) await sleep(100);
  if (!fs.existsSync(downloaded) || !reference.equals(fs.readFileSync(downloaded))) {
    console.error('FAIL: 浏览器下载的 txt 与 Python 示例不一致');
    process.exitCode = 1;
  } else {
    console.log('txt matches Python example');
  }

  // ---- 简谱预览：默认折叠且**没有预生成**
  const pvOpen = await ev('document.getElementById("preview-box").open');
  const pvLen = await ev('document.getElementById("preview").textContent.length');
  console.log('preview details open =', pvOpen);
  console.log('preview length before expand =', pvLen);
  if (pvOpen !== false) { console.log('FAIL: 简谱预览应默认折叠'); process.exitCode = 1; }
  if (pvLen !== 0) { console.log('FAIL: 简谱预览不该预生成'); process.exitCode = 1; }

  // 展开后才生成
  await ev('document.getElementById("preview-box").open = true; ' +
           'document.getElementById("preview-box").dispatchEvent(new Event("toggle"))');
  await sleep(800);
  if (await ev("window.timelineCalls") !== 0) {
    console.error("FAIL: 未导图时不应该请求排版数据");
    process.exitCode = 1;
  }
  const pvLen2 = await ev('document.getElementById("preview").textContent.length');
  console.log('preview length after expand =', pvLen2);
  if (!(pvLen2 > 0)) { console.log('FAIL: 展开后应生成简谱'); process.exitCode = 1; }

  console.log('img-btn disabled =', await ev('document.getElementById("img-btn").disabled'));
  console.log('img-note =', JSON.stringify(await ev('document.getElementById("img-note").textContent')));

  // ---- 点「生成图片」
  await ev('document.getElementById("img-btn").click()');
  for (let i = 0; i < 120; i++) {
    await sleep(150);
    if (await ev('!document.getElementById("img-btn").disabled')) break;
  }
  await sleep(600);

  console.log('after export img-note =', JSON.stringify(await ev('document.getElementById("img-note").textContent')));

  const files = fs.readdirSync(DL).filter(function (f) { return f.endsWith('.png'); });
  console.log('downloaded png count =', files.length);
  const R = require('../sky-render.js');
  const song = require('../sky-core.js').readSky(reference)[0];
  const rhythm = require('../sky-core.js').readRhythm(fs.readFileSync(MIDI));
  const plan = R.plan(song, { scale: 2, rhythm });
  // The fixture starts on beat 4 and ends on beat 424.5. MIDI image layout
  // uses four columns per quarter, while bare TXT uses only wall-clock time.
  if (plan.totalCols !== 1683 || plan.barNumbers[0] !== 2 || plan.barNumbers[2] !== 3 ||
      R.plan(song, {scale: 2}).height !== 18352) {
    console.error('FAIL: MIDI 小节或 TXT 时间网格异常');
    process.exitCode = 1;
  }
  const pages = 1;
  if (files.length === 1) {
    const png = fs.readFileSync(path.join(DL, files[0]));
    if (files[0] !== 'flower-dance_格子谱.png' || png.readUInt32BE(16) !== 1068 ||
        png.readUInt32BE(20) !== plan.height || plan.colsPerRow !== 8 || plan.pageCount !== 1) {
      console.error('FAIL: 输出文件名或长图尺寸错误');
      process.exitCode = 1;
    }
  }
  if (files.length !== pages) {
    console.error('FAIL: expected ' + pages + ' png files');
    process.exitCode = 1;
  }
  if (files.length) {
    console.log('first few:', files.slice(0, 3).join(', '));
    const sizes = files.map(function (f) { return fs.statSync(path.join(DL, f)).size; });
    console.log('sizes:', sizes.slice(0, 3).join(', '));
  }

  // Both styles must coexist in the same directory.
  const numberDir = DL;

  await ev('document.querySelector("input[value=numbers]").click();document.getElementById("img-btn").click()');
  for (let i = 0; i < 140; i++) {
    await sleep(150);
    if (await ev('!document.getElementById("img-btn").disabled')) break;
  }
  await sleep(500);
  const more = fs.readdirSync(numberDir).filter(f => f.endsWith('_简谱.png'));
  if (more.length !== 1 || more[0] !== 'flower-dance_简谱.png' || !fs.existsSync(path.join(DL, 'flower-dance_格子谱.png'))) {
    console.error('FAIL: expected one additional numbers PNG', more);
    process.exitCode = 1;
  } else {
    const num = fs.readFileSync(path.join(numberDir, more[0]));
    const nplan = R.plan(song, {mode: 'numbers', scale: 2, rhythm});
    if (num.readUInt32BE(16) !== 708 || num.readUInt32BE(20) !== nplan.height) {
      console.error('FAIL: 数字谱长图尺寸不符');
      process.exitCode = 1;
    }
    console.log('numbers PNG', num.readUInt32BE(16), num.readUInt32BE(20));
  }

  // 浏览器既可能静默拦截，也可能直接抛错。两种情况下都需要手动保存入口。
  const fallback = await ev(`(async () => {
    const link = document.getElementById('img-open');
    const available = async () => {
      if (link.hidden || link.target !== '_blank' || !link.href.startsWith('blob:')) return false;
      const png = await (await fetch(link.href)).blob();
      return png.type === 'image/png' && png.size > 0;
    };
    if (!await available()) return false;
    const previous = link.href;
    const original = HTMLAnchorElement.prototype.click;
    const button = document.getElementById('img-btn');
    try {
      HTMLAnchorElement.prototype.click = () => { throw new Error('download blocked'); };
      button.click();
      for (let i = 0; i < 140 && button.disabled; i++) await new Promise(r => setTimeout(r, 150));
    } finally {
      HTMLAnchorElement.prototype.click = original;
    }
    return !button.disabled && document.getElementById('img-note').textContent.includes('自动下载失败')
      && previous !== link.href && await available();
  })()`);
  if (fallback !== true) {
    console.error('FAIL: 图片下载失败提示或手动保存链接不可用', fallback);
    process.exitCode = 1;
  }

  const bothDir = path.join(DL, 'both');
  fs.mkdirSync(bothDir);
  await send('Browser.setDownloadBehavior', { behavior: 'allow', downloadPath: bothDir });
  const names = await ev(`(async () => {
    document.querySelector('input[value=both]').click();
    const button = document.getElementById('img-btn');
    button.click();
    for (let i = 0; i < 240 && button.disabled; i++) await new Promise(r => setTimeout(r, 150));
    return Array.from(document.querySelectorAll('#img-files a'), a => a.download);
  })()`);
  await sleep(500);
  console.log('combined export:', names);
  const expected = ['flower-dance_格子谱.png', 'flower-dance_简谱.png'];
  if (JSON.stringify(names) !== JSON.stringify(expected) || fs.readdirSync(bothDir).length !== 2 ||
      !expected.every(f => fs.existsSync(path.join(bothDir, f)) &&
        fs.readFileSync(path.join(bothDir, f)).equals(fs.readFileSync(path.join(DL, f))))) {
    console.error('FAIL: 双图输出与两次单独导出不一致');
    process.exitCode = 1;
  }

  if (await ev("window.timelineCalls") !== 1) {
    console.error("FAIL: 同次转换的多次导图应复用排版数据");
    process.exitCode = 1;
  }
  const drift = await ev('document.getElementById("opt-low-drift").checked');
  if (drift !== false) throw new Error('低漂移必须默认关闭');
  await ev('document.getElementById("opt-low-drift").click()');
  // 复用同一曲目，确认强制恒速后不再显示原曲变速范围。
  await ev('document.getElementById("opt-bpm").value = "120"');
  await checkFlowerDanceTempo('强制恒速 BPM', '120', false);
  if (await ev('document.querySelector("#img-open[hidden]:not([href])") !== null && !document.querySelector("#img-files a")') !== true) {
    console.error('FAIL: 重新转换后旧图片链接未清除');
    process.exitCode = 1;
  }
  await ev('document.getElementById("opt-bpm").value = ""');

  // Check the actual option wiring on a long uniform sequence.
  const adjusted = await ev(`(async () => {
    const events = [];
    for (let i = 0; i <= 1152; i++)
      events.push([i*480,144,60,90], [i*480+1,128,60,0]);
    const data = new DataTransfer();
    data.items.add(new File([SkyCore.writeMidiFile(events,480,0,145631)], "drift.mid"));
    const input = document.getElementById("file-input");
    input.files = data.files;
    input.dispatchEvent(new Event("change"));
    const button = document.getElementById("convert-btn");
    const wait = async () => {
      for(let i=0;i<100 && button.disabled;i++) await new Promise(r=>setTimeout(r,25));
    };
    await wait();
    button.click();
    await wait();
    const detail = document.getElementById("detail-line");
    const fitted = detail.textContent.includes("最大偏差 2 ms");
    document.getElementById("opt-low-drift").click();
    button.click();
    await wait();
    return fitted && detail.textContent.includes("最大偏差 425 ms");
  })()`);
  console.log('low drift on/off:', adjusted);
  if (adjusted !== true) process.exitCode = 1;

  // Exercise the actual UI formatter at the 1% boundary.
  const rates = await ev(`(async () => {
    const result = [];
    for (const count of [100, 200]) {
      const events = [];
      for (let i = 0; i < count; i++)
        events.push([i,144,60,90], [i+1,128,60,0]);
      const data = new DataTransfer();
      data.items.add(new File([SkyCore.writeMidiFile(events,1920)], "rate.mid"));
      const input = document.getElementById("file-input");
      input.files = data.files;
      input.dispatchEvent(new Event("change"));
      const btn = document.getElementById("convert-btn");
      const wait = async () => {
        for(let n=0;n<100 && btn.disabled;n++) await new Promise(r=>setTimeout(r,20));
      };
      await wait();
      btn.click();
      await wait();
      result.push(document.querySelectorAll('#stats .stat-value')[5].textContent);
    }
    return result;
  })()`);
  console.log('low melody rates:',rates);
  if (JSON.stringify(rates) !== JSON.stringify(['1%（1/100）','0.5%（1/200）'])) process.exitCode = 1;

  const auto = await ev(`(async () => {
    const toggle = document.getElementById('opt-auto-convert');
    if (toggle.checked) return 'unexpected default';
    document.getElementById('file-clear').click();
    toggle.click();
    const zone = document.getElementById('dropzone');
    const input = document.getElementById('file-input');
    const result = document.getElementById('result');
    const bytes = SkyCore.skyToMidi([{bpm:120, notes:[[0,1,0],[0,2,4],[500,2,2]]}]);
    const files = new DataTransfer();
    files.items.add(new File([bytes],'parts.mid'));
    const wait = async () => {
      for (let i = 0; i < 80 && result.hidden; ++i) await new Promise(r => setTimeout(r,25));
      return !result.hidden && document.getElementById('detail-line').textContent.includes('和弦 2 音');
    };
    input.files = files.files;
    input.dispatchEvent(new Event('change'));
    if (!await wait()) return 'picker';
    document.getElementById('file-clear').click();
    // Clearing the file input can empty its live FileList. A real drop
    // supplies a separate DataTransfer.
    const drop = new DataTransfer();
    drop.items.add(new File([bytes],'parts.mid'));
    zone.dispatchEvent(new DragEvent('drop', {dataTransfer:drop}));
    if (!await wait()) return ['drop', drop.files.length, document.getElementById('error').textContent];
    document.getElementById('file-clear').click();
    drop.items.add(new File([bytes],'second.mid'));
    zone.dispatchEvent(new DragEvent('drop', {dataTransfer:drop}));
    await new Promise(r => setTimeout(r,180));
    toggle.click();
    return result.hidden && document.getElementById('error').textContent.includes('一次只能导入一个');
  })()`);
  console.log('auto convert and multiple-file guard:', auto);
  if (auto !== true) process.exitCode = 1;

  const restored = await ev(`(async () => {
    const picker = document.getElementById('restore-file');
    const mode = document.getElementById('restore-unit');
    const duration = document.getElementById('restore-length');
    const go = document.getElementById('restore-btn');
    const link = document.getElementById('restore-link');
    const transfer = new DataTransfer();
    const sheet = [{bpm:12000,songNotes:[{time:0,key:'1Key0'},{time:70,key:'1Key0'},{time:300,key:'2Key2'}]}];
    transfer.items.add(new File([JSON.stringify(sheet)],'test.local.txt'));
    picker.files = transfer.files;
    picker.dispatchEvent(new Event('change'));
    const check = async () => {
      go.click();
      for(let i=0;i<80 && go.disabled;i++) await new Promise(r=>setTimeout(r,25));
      if (link.hidden || link.download !== 'test.local-restored.mid') return null;
      const buf = await (await fetch(link.href)).arrayBuffer();
      const parsed = SkyCore.readMidi(new Uint8Array(buf));
      return parsed.notes.map(n=>n.dur/96);
    };
    const first = await check();
    mode.value='noteMs';
    mode.dispatchEvent(new Event('change'));
    if(!link.hidden || link.hasAttribute('href')) return 'old link';
    duration.value = '80';
    const second = await check();
    duration.value = '0';
    duration.dispatchEvent(new Event('input'));
    go.click();
    return [first,second,link.hidden];
  })()`);
  console.log('TXT restore:', restored);
  if (JSON.stringify(restored) !== '[[70,100,100],[70,80,80],true]') process.exitCode = 1;

  console.log('page errors:' , errs.length ? errs.slice(0, 2) : 'none');
  if (errs.length) process.exitCode = 1;
  ws.close();
  proc.kill();
  await sleep(400);
  process.exit(process.exitCode || 0);
})().catch(function (e) { console.error('FAILED:', e && e.message); process.exit(1); });
