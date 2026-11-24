import React from "react";
import { createRoot } from "react-dom/client";
import { flushSync } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import App from "./App";
import "./styles.css";

const container = document.getElementById("root")!;
const root = createRoot(container);

// 主窗口在 tauri.conf.json 里是 `visible: false`。WebView2 初始化期间窗口里还没有
// 任何内容，如果这时窗口已经可见，用户看到的就是一片空白——浅色主题下是白屏，
// 系统深色主题下是黑屏，首次启动（运行时冷启动）时尤其明显。
//
// 这里用 flushSync 让首屏同步提交，窗口显示时 DOM 里已经是真实界面；
// index.html 里的启动画面则覆盖"脚本还没跑起来"这一段。
flushSync(() => {
  root.render(
    <React.StrictMode>
      <App />
    </React.StrictMode>
  );
});

// createRoot 不保证清掉容器里的静态节点，显式移除启动画面，避免和主界面叠在一起
document.getElementById("boot")?.remove();

// 通知 Rust 侧把窗口显示出来。失败不致命：Rust 侧有 4s 超时兜底
// （见 lib.rs 的 setup），不会出现"点了没反应"。
const reveal = () => {
  invoke("window_ready").catch(() => {});
};

// 窗口此时还是隐藏的，隐藏页面里 rAF 会被节流甚至不触发，所以用定时器而不是
// requestAnimationFrame。flushSync 已经保证 DOM 就绪，这里让出一拍即可。
setTimeout(reveal, 0);
// 双保险：Rust 侧重复 show 无副作用
setTimeout(reveal, 60);
