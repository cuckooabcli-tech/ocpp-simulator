# OCPP 联调台

[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/Platform-Windows%2010%201803%2B-blue.svg)](https://github.com/cuckooabcli-tech/charge-simulator/releases)

**免费、本地运行的 OCPP 1.6J / 2.0.1 联调工具。免注册、不上云、不需要任何硬件。**

在自己电脑上验证桩与平台之间的每一帧报文——在部署前、出厂前、甩锅给网络之前。

[English](README.md) · [官网](https://linkchargehub.com/zh-cn/) · [在线 OCPP 测试](https://linkchargehub.com/zh-cn/ocpp-test/) · [在线演示](https://linkchargehub.com/zh-cn/demo/)

![本地 Mock CSMS 收到真实桩的 注册 → 鉴权 → 启动 → 电表 → 结束 报文](demo.gif)

*本地 Mock CSMS 模式：桩连进来，每一帧连同原始 JSON 落在日志里 —— 几秒内 21 帧。*

---

## 为什么做这个

做 OCPP 对接的人都会遇到同一个问题：**问题到底出在桩、平台，还是两者的报文格式？**

为了查一个 `BootNotification` 去搭一套真 CSMS（Java + 数据库 + Docker）成本太高；把桩发到客户那边才发现 `TransactionEvent` 格式不对，成本更高。

这个工具把链路两端都给你，而且都在本地：

- **虚拟充电桩** —— 你的电脑扮演一台桩，去连**你的 CSMS**。适合做平台/运营系统的人。
- **本地 Mock CSMS** —— 你的电脑在 `ws://127.0.0.1:<端口>/<桩编号>` 监听，让**真实充电桩**连上来。适合桩厂和做设备调试的人。

不需要账号，没有遥测，不经过云端。全部在一个桌面窗口里完成。

## 功能

| | |
|---|---|
| **协议** | OCPP 1.6J 与 OCPP 2.0.1（WebSocket / JSON） |
| **两个方向** | 虚拟桩（出站连 CSMS）、本地 Mock CSMS（入站接真桩） |
| **一键冒烟测试** | 依次发送 注册 → 心跳 → 状态 → 鉴权 → 启动 → 电表 → 结束，逐步检查应答 |
| **实时报文日志** | 每一条 CALL / CALLRESULT / CALLERROR，含方向、时间、原始 JSON |
| **手动指令** | 点一下从任意一侧发一条报文，观察对端反应 |
| **桩上报自检** | 列出实际观察到的上报动作（BootNotification / Heartbeat / StatusNotification / Authorize / TransactionEvent） |
| **日志导出** | 把完整报文日志存到本地 |
| **诊断报告** | 一键生成，自动脱敏：认证信息打码、桩编号掩码、URL 参数去除 |
| **Basic 认证** | 支持启用了 HTTP Basic Auth 的 CSMS（如 SteVe、前置网关） |
| **中英双语** | 界面跟随系统语言，中文环境用中文，其余用英文 |
| **纯本地** | 除非你主动提交诊断报告，否则没有任何数据离开本机 |

> **边界说明**：这是纯软件工具。我们不造桩、不卖桩、不做现场、不抽成。见 [LinkChargeHub](https://linkchargehub.com/zh-cn/)。

## 下载

Windows 安装包发布在 [Releases 页面](https://github.com/cuckooabcli-tech/charge-simulator/releases)。

运行环境：Windows 10 1803 或更高版本（需要 WebView2）。

## 从源码构建

前置条件：

- [Node.js](https://nodejs.org/) 20 LTS 或更高
- [Rust](https://rustup.rs/) 1.77 或更高（Windows 上需 Visual Studio C++ Build Tools）
- Windows 10 1803+（WebView2 运行环境）

```bash
git clone https://github.com/cuckooabcli-tech/charge-simulator.git
cd charge-simulator

npm install

# 只跑前端（http://localhost:1420，快速迭代）
npm run dev

# 完整桌面应用 -> src-tauri/target/release/bundle/nsis/
npx tauri build
```

目录结构：

```
src/                 React + TypeScript 界面
src-tauri/           Tauri 外壳、命令层、本地 WebSocket 服务（Rust）
crates/ocpp-core/    OCPP 帧编解码、动作目录、应答构造、脱敏
```

## 快速上手

### 测试自己的 CSMS（虚拟充电桩）

1. 新建测试 → 模式选 **虚拟充电桩** → 协议选 **1.6J** 或 **2.0.1**
2. 填充电桩编号（要与 CSMS 里登记的一致）和 CSMS 地址，例如 `wss://你的域名/ocpp/CP-001`
3. 点 **创建并连接** —— 日志里会出现握手和 `BootNotification`
4. 点 **跑一遍冒烟测试**，逐条看 PASS / FAIL

### 测试真实充电桩（本地 Mock CSMS）

1. 新建测试 → 模式选 **本地 Mock CSMS** → 选协议 → 设置本地端口（默认 `8888`）
2. 点 **创建并连接**，复制生成的地址：`ws://127.0.0.1:<端口>/<桩编号>`
3. 把它填到充电桩的 CSMS 地址里（子协议 `ocpp1.6` 或 `ocpp2.0.1`）
4. 重启或重连充电桩，日志和自检列表里就能看到它的上报

> 本地地址只有本机可访问。桩在另一台机器上时需要内网穿透，或者直接用[在线测试工具](https://linkchargehub.com/zh-cn/ocpp-test/)——它会给你一个公网 `wss://` 地址。

## 隐私

应用在本地运行，默认不发任何网络请求。仅有的两处出站请求是：

- 可选的检查更新，以及
- **你主动选择提交**的诊断报告。

报告发送前会在本地脱敏：Basic 认证口令、刷卡 ID / 桩编号、URL 查询参数都会被遮盖。提交前你可以完整预览。

## 当前状态

v0.1.6，Windows x64。协议覆盖是有意做成"部分支持"，并且说实话：

- **已覆盖** —— 两个版本的核心报文：注册、心跳、状态、鉴权、启停、电表、远程指令、配置读写、固件状态、安全事件、透传。
- **未覆盖** —— 智能充电配置（SmartCharging profile）、证书管理、ISO 15118 即插即充。依赖这些能力的对接，本工具暂时答不了。

补一个动作通常只是 `crates/ocpp-core/src/actions.rs` 加一条、再写一个应答体，是一个合适的第一个 PR。

macOS / Linux 版计划中但尚未开工。协议核心与平台无关，差别只在打包。

## 参与贡献

提 issue 提供报文，和提 PR 一样有用 —— 具体见 [CONTRIBUTING.md](CONTRIBUTING.md)：一份有用的 bug 报告要包含什么、怎么跑测试、改哪一块代码。

如果这个工具帮你省了一个下午，点个 star 能让更多做对接的工程师找到它。这就是全部的推广计划。

## 许可

[MIT](LICENSE) —— 随便用、随便改、随便商用，除了保留许可声明外没有任何附加要求。

---

由 [LinkChargeHub](https://linkchargehub.com/zh-cn/) 维护。给那些宁愿调协议、也不想伺候 Docker 容器的人做的。
