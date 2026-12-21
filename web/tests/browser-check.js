const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const os = require('os');

const CHROME = process.env.CHROME_PATH || 'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe';
const WEB_DIR = path.resolve(__dirname, '..');
const MIDI = path.resolve(__dirname, '..', '..', 'examples', 'flower-dance', 'input.mid');

function sleep(ms) { return new Promise(function (r) { setTimeout(r, ms); }); }

(async function () {
  const userDir = path.join(os.tmpdir(), 'sky-profile-' + Date.now());
  const proc = spawn(CHROME, [
    '--headless=new', '--disable-gpu',
    '--remote-debugging-port=9333',
    '--user-data-dir=' + userDir,
    'about:blank'
  ], { stdio: 'ignore' });

  let ver = null;
  for (let i = 0; i < 60; i++) {
    await sleep(300);
    try { const r = await fetch('http://127.0.0.1:9333/json/version'); ver = await r.json(); break; } catch (e) {}
  }
  if (!ver) { console.log('NO DEVTOOLS'); proc.kill(); process.exit(1); }
  console.log('chrome ok');

  const targets = await (await fetch('http://127.0.0.1:9333/json/list')).json();
  const page = targets.find(function (t) { return t.type === 'page'; });
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise(function (r) { ws.onopen = r; });

  let id = 0;
  const pending = new Map();
  const events = [];
  ws.onmessage = function (ev) {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
    else if (m.method) events.push(m);
  };
  function send(method, params) {
    return new Promise(function (res) {
      const myId = ++id;
      pending.set(myId, res);
      ws.send(JSON.stringify({ id: myId, method: method, params: params || {} }));
    });
  }
  async function evaluate(expr) {
    const r = await send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true });
    if (r.result && r.result.exceptionDetails) return 'EXCEPTION: ' + (r.result.exceptionDetails.text || '');
    return r.result && r.result.result ? r.result.result.value : undefined;
  }

  await send('Page.enable');
  await send('Runtime.enable');
  await send('Log.enable');

  const url = process.env.M2SKY_TEST_URL ||
    require('url').pathToFileURL(process.env.M2SKY_TEST_HTML || path.join(WEB_DIR, 'index.html')).href;
  await send('Page.navigate', { url: url });
  await sleep(2500);

  const loaded = await evaluate("JSON.stringify({core: typeof window.SkyCore, render: typeof window.SkyRender, coreVer: window.SkyCore && window.SkyCore.VERSION, renderVer: window.SkyRender && window.SkyRender.VERSION})");
  console.log('loaded:', loaded);

  // 用十六进制数组注入，避免 base64 里的 + / = 在表达式里被破坏
  const midiHex = fs.readFileSync(MIDI).toString('hex');
  const inject = '(function(){ var hex = "' + midiHex + '"; var n = hex.length/2; var u8 = new Uint8Array(n); for (var i=0;i<n;i++) u8[i] = parseInt(hex.substr(i*2,2),16); window.__testBytes = u8; return u8.length; })()';
  const setFile = await evaluate(inject);
  console.log('injected bytes:', setFile);

  const convExpr = [
    '(function(){ try {',
    'var core = window.SkyCore;',
    
    'var res = core.convert(window.__testBytes, { fileName: "test.mid", transpose: "auto", grid: 0.25, maxPoly: 0, pitchLevel: 0, encoding: "utf-16", bitsPerPage: 16, root: 60, ppq: 480, noteLen: 0.25, virtualNotes: false });',
    'window.__conv = res;',
    'return JSON.stringify({ notes: res.notes.length, name: res.fileName });',
    '} catch(e) { return "ERR: " + e.message; } })()'
  ].join(' ');
  const converted = await evaluate(convExpr);
  console.log('converted:', converted);

  const renderExpr = [
    '(function(){ try {',
    'var core = window.SkyCore, R = window.SkyRender;',
    'var songs = core.readSky(window.__conv.bytes);',
    'var canvases = R.renderSong(songs[0], { mode:"keys", scale:2 });',
    'window.__cv = canvases;',
    'var out = []; for (var i=0;i<canvases.length;i++) out.push(canvases[i].width + "x" + canvases[i].height);',
    'return JSON.stringify({ pages: canvases.length, sizes: out.slice(0,3) });',
    '} catch(e) { return "ERR: " + e.message; } })()'
  ].join(' ');
  const renderInfo = await evaluate(renderExpr);
  console.log('render keys:', renderInfo);

  const renderNumExpr = [
    '(function(){ try {',
    'var core = window.SkyCore, R = window.SkyRender;',
    'var songs = core.readSky(window.__conv.bytes);',
    'var canvases = R.renderSong(songs[0], { mode:"numbers", scale:2 });',
    'return JSON.stringify({ pages: canvases.length, first: canvases[0].width + "x" + canvases[0].height });',
    '} catch(e) { return "ERR: " + e.message; } })()'
  ].join(' ');
  const renderNum = await evaluate(renderNumExpr);
  console.log('render numbers:', renderNum);

  const blobExpr = [
    '(async function(){ try {',
    'var R = window.SkyRender;',
    'var b = await R.toBlob(window.__cv[0]);',
    'return JSON.stringify({ size: b.size, type: b.type });',
    '} catch(e) { return "ERR: " + e.message; } })()'
  ].join(' ');
  console.log('toBlob:', await evaluate(blobExpr));

  const d1 = await evaluate("window.__cv[0].toDataURL('image/png')");
  if (typeof d1 === 'string' && d1.indexOf('data:image/png') === 0) {
    fs.writeFileSync(path.join(__dirname, 'out-keys.png'), Buffer.from(d1.split(',')[1], 'base64'));
    console.log('saved out-keys.png');
  } else { console.log('dataUrl keys failed:', String(d1).slice(0,200)); }

  const d2 = await evaluate([
    '(function(){ var core = window.SkyCore, R = window.SkyRender;',
    'var songs = core.readSky(window.__conv.bytes);',
    'var cv = R.renderSong(songs[0], { mode:"numbers", scale:2 });',
    'return cv[0].toDataURL("image/png"); })()'
  ].join(' '));
  if (typeof d2 === 'string' && d2.indexOf('data:image/png') === 0) {
    fs.writeFileSync(path.join(__dirname, 'out-numbers.png'), Buffer.from(d2.split(',')[1], 'base64'));
    console.log('saved out-numbers.png');
  } else { console.log('dataUrl numbers failed:', String(d2).slice(0,200)); }

  const errs = events.filter(function (e) { return e.method === 'Runtime.exceptionThrown' || e.method === 'Log.entryAdded'; });
  console.log('page errors:', errs.length ? JSON.stringify(errs.slice(0,2)).slice(0,500) : 'none');

  ws.close();
  proc.kill();
  await sleep(500);
  process.exit(0);
})().catch(function (e) { console.error('FAILED:', e && e.message); process.exit(1); });