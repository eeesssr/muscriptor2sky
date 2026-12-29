# muscriptor2sky 网页版

[打开在线版](https://eeesssr.github.io/muscriptor2sky/) · [更新日志](CHANGELOG.md) · [JavaScript API](API.md) · [源码](https://github.com/eeesssr/muscriptor2sky/tree/main/web)

[下载离线版 2.2.2](https://github.com/eeesssr/muscriptor2sky/releases/download/desktop-v2.2.2/m2sky-web-2.2.2.zip)，解压后打开 `index.html`，保留同目录的脚本。转换和绘图都在浏览器中完成，在线版首次加载和更新时会请求站点资源。

## MIDI 转光遇琴谱

选择或拖入一个 MIDI，点「转换」→「下载 .txt」。手机可以把在线版添加到主屏幕。

- **双图**　在「导出图片」选择「格子谱+简谱」。默认每行 8 格，勾选「每 8 行分页」可分张下载。浏览器拦截连续下载时，可点文件名保存。
- **节奏**　长曲逐渐错拍时可勾选「减少长曲累计漂移」。网格设为 0 则保留原始起音到毫秒，可能产生兼容性提示。
- **声部**　建议将两条 MIDI 轨命名为 `Melody` 和 `Chords`。复音上限 1 表示每次只按一键，只有伴奏起音时仍会保留一键。

## TXT 还原 MIDI

展开「从 SkyStudio TXT 还原 MIDI」，选择琴谱和音长，点「生成 MIDI」→「下载 MIDI」。多曲目文件只还原第一首。

音长可选自动、毫秒或谱面拍。自动使用 0.25 谱面拍和 100 毫秒中的较大值。自动和毫秒模式遇同声部同键重奏会提前收音。

## 开发

请修改 `main` 分支的 `web/` 目录。`gh-pages` 由工作流生成。离线脚本 `sky-core.js` 内嵌 Rust/WASM，`sky-render.js` 使用共用时间轴和 Canvas 绘图。测试方法见[浏览器测试说明](https://github.com/eeesssr/muscriptor2sky/blob/main/web/tests/browser.md)。

[MIT 许可](https://github.com/eeesssr/muscriptor2sky/blob/main/LICENSE)
