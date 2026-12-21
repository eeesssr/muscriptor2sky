# muscriptor2sky 网页版

> **这个分支是自动生成的，请不要直接在这里修改。**
> 源码在 [`main`](https://github.com/eeesssr/muscriptor2sky) 分支的 `web/` 目录，
> 每次网页或 Rust 内核有改动，GitHub Actions 会自动把它发布到这里。
> 在这里提交的任何改动，下次部署都会被覆盖。

在线使用：**https://eeesssr.github.io/muscriptor2sky/**

---

## 2.1.0 更新日志（2026-12-21）

- 转换结果和图片显示 MIDI 速度。变速曲显示起始速度，转换详情列出速度范围。TXT 计时方式保持不变。
- 页面和离线缓存使用同一版本的脚本，修复升级后导图可能失败的问题。生成长图后也可以手动保存。

## 2.0.2 更新日志（2026-12-20）

修复低百分比显示，隐藏标题时仍可保留图例。新版 WASM 保留声部，拒绝混合独立的 Type 2 MIDI 轨道，校验全部曲目与非负整数毫秒。离线应用更新后请刷新一次。

## 2.0.1 更新日志（2026-12-20）

和桌面版、Python、Skill 共用 Rust 内核。WASM 嵌入 `sky-core.js`，保留双击打开、PWA 离线使用和原有同步 API。首次更新请联网刷新页面，核对页脚版本。

## 1.7.1_web 更新日志（2026-12-20）

- 每行最多 8 格，默认每首生成一张 PNG。长图分段绘制，减少手机浏览器的画布占用。需要多张图片时勾选「每 8 行分页」。

## 1.7.0_web 更新日志（2026-12-19）

- 跟随 MIDI 变速，避免长段等分音符出现零间隔或双倍间隔。时间网格设为 0 时只做毫秒取整，无法通过网格校验时显示提示。
- 高级选项增加三连音、四键上限、最低键音高和强制恒速。留空 BPM 会保留曲中速度变化。
- 合并同一时刻的重复键后再限制复音。旋律和伴奏共用吸附方向，实验性虚音也遵守复音上限。
- 预览复用转换结果。图片逐页生成，按内容调整每页高度，压缩细网格的空列。更新离线缓存版本。

## 这是什么

把 MIDI 文件转成光遇（Sky: Children of the Light）15 键琴谱的工具，
输出 SkyStudio 能直接读的 `.txt`。

**全程在浏览器里完成，文件不会上传到任何服务器。**
首次加载和更新 PWA 会请求站点资源，转换和绘图只使用本地数据。

## 怎么用

1. 浏览器打开 https://eeesssr.github.io/muscriptor2sky/
2. 把 `.mid` 拖进虚线框（手机上是点一下选文件）
3. 点「转换」
4. 点「下载 .txt」

得到的 `.txt` 直接导入 SkyStudio 或各种光遇弹琴工具即可。

手机上还可以「添加到主屏幕」，装成 App 用（PWA，支持离线）。

## 目录说明

| 文件 | 说明 |
|---|---|
| `index.html` | 页面本体（HTML + CSS + JS 全在一个文件里，无外部依赖） |
| `sky-core.js` | 由 `tools/build_web.py` 生成，包含 WASM、加载器与 JS 接口 |
| `sky-render.js` | 图片导出，是 `render.py` 的 JavaScript 移植（Canvas 绘制） |
| `sw.js` | Service Worker，负责离线缓存 |
| `manifest.webmanifest` | PWA 清单 |
| `API.md` | 核心的接口契约 |
| `.nojekyll` | 关闭 Jekyll 处理，让静态文件原样发布 |

## 与命令行版的关系

网页版和命令行版跑的是**同一套算法**，输出**逐字节相同**。

这不是靠人工核对保证的，而是靠自动化的交叉校验：

- `tools/gen_fixtures.py` 通过 Python 绑定校验 13 个基准夹具、124 个用例，
  覆盖白键、黑键、音域越界、复音限制、同键合并、变速、无 tempo、
  极密十六分音符、空 MIDI 等分支
- `web/tests/core.test.js` 用 Node 内置测试器逐字节比对，并独立核对起音时间和键位。

所以你在网页上得到的谱面，和本地跑命令行得到的是完全一样的文件。

## 导出图片

转完之后除了下载 `.txt`，还能直接导出图片 —— 手机相册就能看，
不用装 SkyStudio，也不用截图。

两种版式：

- **键位谱**：每个时刻一个 5×3 方格，亮格就是要按的键。
  5×3 就是游戏里 15 键乐器的真实排布，不用认简谱也能照着弹。
- **数字谱**：竖排简谱数字 `1-7 / 1'-7' / 1''`。

两种版式都默认每行 8 格，整首一张竖向长图。可勾选「每 8 行分页」手动切换为多张。

`sky-render.js` 是 `render.py` 的移植。PNG 没法逐字节比对，但**布局算法**
照搬 Python 版 —— `web/tests/render.test.js` 里有一组断言，直接比对
「同样输入下 JS 算出的画布尺寸必须等于 Python 版」。

## 用命令行

需要批量处理或者写脚本时，用 [`main`](https://github.com/eeesssr/muscriptor2sky) 分支的命令行版：

```bash
git clone https://github.com/eeesssr/muscriptor2sky.git
cd muscriptor2sky
python -m pip install -e .
python -m muscriptor2sky song.mid -n "曲名" -a "作者" --verify
```

## 许可

[MIT](https://github.com/eeesssr/muscriptor2sky/blob/main/LICENSE)

本项目只做格式转换，不附带任何乐谱。转谱他人作品请自行取得授权。
