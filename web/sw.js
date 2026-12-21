/* muscriptor2sky service worker
 * 作用：缓存 index.html / sky-core.js / sky-render.js / manifest.webmanifest，
 * 让页面离线可用。
 * 注意：file:// 下 service worker 根本不会注册成功，注册代码在 index.html 里用 try/catch 静默失败。
 */
'use strict';

/* 更新脚本时同步修改 index.html 的 ?v=，同版本修订递增末尾序号。 */
var CACHE_VERSION = '2.0.2-2';
var CACHE_PREFIX = 'muscriptor2sky-cache-';
var CACHE_NAME = CACHE_PREFIX + 'v' + CACHE_VERSION;

/* 只缓存应用静态资源，全部是相对路径，部署到任意子目录都能用 */
var PRECACHE = [
  './index.html',
  './sky-core.js?v=' + CACHE_VERSION,
  './sky-render.js?v=' + CACHE_VERSION,
  './manifest.webmanifest'
];

/* 离线时的兜底页面 */
var FALLBACK_URL = './index.html';

self.addEventListener('install', function (event) {
  event.waitUntil(
    caches.open(CACHE_NAME).then(function (cache) {
      // Only activate when the entire offline app (including WASM) is available.
      return cache.addAll(PRECACHE.map(url => new Request(url, { cache: 'reload' })));
    }).then(function () {
      /* 新版本立即接管，不用等所有标签页关闭 */
      return self.skipWaiting();
    })
  );
});

self.addEventListener('activate', function (event) {
  event.waitUntil(
    caches.keys().then(function (keys) {
      /* 清理所有旧版本缓存，避免更新后还拿到旧文件 */
      return Promise.all(keys.map(function (key) {
        if (key !== CACHE_NAME && key.indexOf(CACHE_PREFIX) === 0) {
          return caches.delete(key);
        }
        return null;
      }));
    }).then(function () {
      return self.clients.claim();
    })
  );
});

function isSameOrigin(url) {
  try {
    return new URL(url, self.location.href).origin === self.location.origin;
  } catch (e) {
    return false;
  }
}

self.addEventListener('fetch', function (event) {
  var request = event.request;
  if (request.method !== 'GET') return;
  if (!isSameOrigin(request.url)) return;

  /* 新页面可能先于新 SW 到达，不能覆盖当前离线包里的 index.html。 */
  if (request.mode === 'navigate') {
    event.respondWith(
      fetch(request).catch(function () {
        return caches.match(FALLBACK_URL, { cacheName: CACHE_NAME }).then(function (cached) {
          return cached || new Response(
            '<!DOCTYPE html><meta charset="utf-8"><title>离线</title><p>当前处于离线状态，且没有可用缓存。请联网后刷新一次。</p>',
            { status: 200, headers: { 'Content-Type': 'text/html; charset=utf-8' } }
          );
        });
      })
    );
    return;
  }

  /* 只读本次安装的资源，保留查询参数。新版本的脚本直接从网络取。 */
  event.respondWith(
    caches.match(request, { cacheName: CACHE_NAME }).then(function (cached) {
      return cached || fetch(request);
    })
  );
});

/* 支持页面主动要求新 SW 立刻接管（可选，页面没用到也不影响） */
self.addEventListener('message', function (event) {
  var data = event.data;
  if (data && data.type === 'SKIP_WAITING') {
    self.skipWaiting();
  }
});
