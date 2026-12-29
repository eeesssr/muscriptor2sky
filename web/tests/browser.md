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

需要本机安装 Chrome 或兼容的 Chromium 浏览器。默认使用 Windows 的 Chrome 安装路径，可用环境变量 `CHROME_PATH` 指定其他可执行文件。若浏览器禁用本地文件，可从 `web/` 启动本地 HTTP 服务并将 `M2SKY_TEST_URL` 指向测试页面。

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
loaded: {"core":"object","render":"object","coreVer":"2.2.2","renderVer":"2.2.2"}
converted: {"notes":2242,"name":"test.txt"}
render keys: {"pages":1,"sizes":["1068x18352"]}
render numbers: {"pages":1,"first":"708x21343"}
toBlob: {"size":...,"type":"image/png"}
```

以上尺寸来自单独读取 TXT 的路径。MIDI 直出按拍位排版，示例尺寸为 1068 × 17932 和 708 × 20605。端到端测试还验证时间轴按需生成和复用、低漂移开关及本地 TXT 还原。PNG 体积随字体和浏览器而变。端到端脚本另校验下载的 txt 与 Python 示例逐字节一致、预览按需生成，以及 PNG 下载数与分页数一致。模拟浏览器拒绝自动下载时，手动保存链接应仍可读取 PNG。重新转换后旧链接应移除。

尺寸要和 `sky2png --scale 2` 的输出对得上，否则说明
JS 移植和 Python 版跑偏了。

## 离线缓存升级回归

这个场景要用 localhost 或 HTTPS，`file://` 不会注册 Service Worker。

1. 用临时目录提供 1.7.0（`4a50f98`）的 `web/`，打开页面，等旧 Service Worker 接管。
2. 在相同地址将目录内容换成待测的 `web/`，保留浏览器缓存，重新进入该地址一次。
3. **不要再次刷新**，转换示例 MIDI 并生成图片。旧版渲染器没有 `pagePng`，使用未修复的 `71e6f55` 时可复现 `R.pagePng is not a function`。修复后第一次进入就应下载完整 PNG。
4. 等新版 Service Worker 激活，停止服务器，再打开同一地址，确认离线转换和导图仍然可用。

## 已知坑

- **canvas 的 `font` / `textAlign` / `textBaseline` 是全局状态**。
  画图例时改了 `textAlign = 'center'` 却没还原，后面的标题就会居中对齐、
  被画到画布外面去。所有 `draw*` 函数都必须 `ctx.save()` / `ctx.restore()`。
- `SkyCore.convert()` 收的是**原始字节**，不是 `readMidi()` 的结果。
- 注入二进制数据用十六进制字符串，别用 base64 —— 后者含 `+` / `/`，
  拼进 JS 表达式容易被破坏。
