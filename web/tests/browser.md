# 浏览器端测试（drawPage）

`sky-render.js` 的纯计算部分（`buildGrid` / `plan`）由
`web/tests/render.test.js` 在 Node 里覆盖。

但真正把像素画到 canvas 上的 `drawPage` 需要真实浏览器 —— Node 里没有
`document.createElement('canvas')`。这部分靠启动 Chrome 的 DevTools 协议验证。

## 为什么不用 puppeteer

本仓库坚持零依赖（`web/` 不跑 `npm install`）。puppeteer 会拖进一整个
Chromium，和这个原则冲突。Chrome DevTools Protocol 本身就是一个 WebSocket，
Node 22+ 内置了 `WebSocket` 和 `fetch`，够用了。

## 跑法

需要本机装了 Chrome（Edge 也行，改一下路径）。

```bash
node web/tests/browser-check.js
node web/tests/e2e-check.js
```

脚本会：

1. 用 `--headless=new --remote-debugging-port` 起一个临时 Chrome
2. 打开 `web/index.html`（`file://` 协议，不需要起服务器）
3. 检查 `SkyCore` / `SkyRender` 两个全局是否加载成功
4. 把 `examples/flower-dance/input.mid` 的字节注入页面
5. 调 `SkyCore.convert` 转出琴谱，再用 `SkyRender.renderSong` 画图
6. 把第一页写成 PNG，人工看一眼

预期输出：

```
loaded: {"core":"object","render":"object","coreVer":"1.7.0_web","renderVer":"1.7.0_web"}
converted: {"notes":2242,"name":"test.txt"}
render keys: {"pages":14,"sizes":["2012x916","2012x916","2012x916"]}
render numbers: {"pages":7,"first":"2436x1057"}
toBlob: {"size":...,"type":"image/png"}
```

PNG 体积随字体和浏览器而变。端到端脚本另校验下载的 txt 与 Python 示例逐字节一致、预览按需生成，以及 PNG 下载数与分页数一致。

尺寸要和 `sky2png --scale 2 --max-rows 8` 的输出对得上，否则说明
JS 移植和 Python 版跑偏了。

## 已知坑

- **canvas 的 `font` / `textAlign` / `textBaseline` 是全局状态**。
  画图例时改了 `textAlign = 'center'` 却没还原，后面的标题就会居中对齐、
  被画到画布外面去。所有 `draw*` 函数都必须 `ctx.save()` / `ctx.restore()`。
- `SkyCore.convert()` 收的是**原始字节**，不是 `readMidi()` 的结果。
- 注入二进制数据用十六进制字符串，别用 base64 —— 后者含 `+` / `/`，
  拼进 JS 表达式容易被破坏。
