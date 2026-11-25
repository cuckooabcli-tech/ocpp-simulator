import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import logoUrl from "./assets/logo.png";

// ---------------------------------------------------------------- 类型
type Mode = "cp" | "csms";
type Version = "1.6" | "2.0.1";
type Lang = "zh" | "en";

interface Frame {
  seq: number; ts: string; dir: "in" | "out" | "sys";
  frameType?: number; id?: string; action?: string;
  payload?: unknown; error?: unknown; note?: string;
}
interface SessionInfo {
  id: string; port: number; version: string; mode: string;
  cpId: string; connected: boolean; connectedCp?: string | null;
  csmsUrl?: string | null; authUser?: string | null;
}
interface ActionDef { key: string; action: string; label: string; group: string; hint?: string }
interface CheckItem { action: string; seen: boolean }

// ---------------------------------------------------------------- 文案
const T = {
  zh: {
    badge: "免注册 · 纯软件 · 本地运行",
    title: "OCPP 联调台",
    subtitle: "不换硬件，不连云端。在你自己的电脑上验证桩与平台的每一次报文。",
    boundary: "不造桩 · 不卖桩 · 不到现场 · 不抽成",
    configTitle: "新建测试",
    mode: "模式",
    modeCp: "虚拟充电桩",
    modeCpHint: "连你的 CSMS，模拟一台桩上报报文",
    modeCsms: "本地 Mock CSMS",
    modeCsmsHint: "让真实桩连到本机，验证它的上报",
    version: "协议版本",
    cpId: "充电桩编号",
    cpIdHint: "通常与你 CSMS 里登记的桩编号一致",
    port: "本地端口",
    portHint: "真实桩连到 ws://127.0.0.1:端口/桩编号",
    csmsUrl: "CSMS 地址（虚拟桩用）",
    csmsUrlHint: "必须是 ws:// 或 wss://，通常形如 wss://你的域名/ocpp/<桩编号>",
    auth: "Basic 认证（可选）",
    authUser: "用户名",
    authPass: "密码",
    authHint: "面向启用了 HTTP Basic Auth 的 CSMS（如 SteVe、前置网关）",
    device: "设备信息（可选）",
    vendor: "厂商", model: "型号", serial: "序列号", firmware: "固件版本",
    idTag: "刷卡 ID", meterStart: "起始电表读数 (Wh)", energy: "电量 (Wh)",
    create: "创建并连接", stop: "停止会话", running: "运行中",
    statusIdle: "未启动", statusListening: "已监听，等待桩接入", statusConnected: "已连接",
    connectTo: "充电桩接入地址", copy: "复制地址",
    connectHint: "把真实桩的 CSMS 地址填为 ws://127.0.0.1:端口/桩编号",
    smoke: "跑一遍冒烟测试", smokeHint: "依次发送核心报文，检查对端应答",
    clear: "清空日志", export: "导出日志", report: "生成诊断报告",
    frames: "报文日志", all: "全部", traffic: "报文", errors: "错误", sys: "系统",
    sent: "已发送", received: "已接收",
    filter: "筛选动作", search: "搜索报文…",
    actions: "手动指令", actionsHint: "点一下发一条，观察对端反应",
    csmsActions: "下发到桩", cpActions: "桩上报",
    selfCheck: "桩上报自检", observed: "已观察到", absent: "未观察到",
    noSession: "先在左侧创建会话",
    emptyFrames: "还没有报文。连接成功后，每一帧收发都会实时出现在这里。",
    demoTitle: "协议通了，下一步看平台",
    demoDesc: "把这台桩接到我们的演示平台，看看真实上报在后台长什么样。",
    demoBtn: "看在线演示",
    reportTitle: "诊断报告已生成",
    reportDesc: "已自动脱敏：认证信息打码、桩编号掩码、URL 去掉参数。你可以先预览，再决定是否发给工程师。",
    preview: "报告预览", noteLabel: "补充说明（可选）",
    email: "邮箱", company: "公司（可选）",
    submit: "发给工程师看看", skip: "不发送，自己留存",
    submitHint: "通常当天回复具体原因。不会拿你的日志做别的用途，不发营销邮件。",
    submitted: "已收到，我们会尽快回复。",
    wizardTitle: "先花 10 秒，配置更适合你的默认值",
    wizardDesc: "只存在本机，不上传。随时可在设置里改。",
    wScenario: "你主要想做什么？",
    wScenarioCsms: "调试真实充电桩（本地 Mock CSMS）",
    wScenarioCp: "测试自己的 CSMS（虚拟桩）",
    wScenarioLearn: "学习 OCPP 协议报文",
    wVersion: "常用协议版本？",
    wDone: "开始使用",
    settings: "偏好设置", about: "关于", checkUpdate: "检查更新",
    site: "官网",
    siteTitle: "在浏览器中打开 LinkChargeHub 官网",
    siteFail: "没能调起系统浏览器，链接已复制到剪贴板，可粘贴到浏览器打开：",
    siteFailNoCopy: "没能调起系统浏览器，请手动在浏览器打开：",
    updateNone: "已是最新版本", updateFound: "发现新版本，是否前往下载？",
    smartHint: "纯软件 · 本地运行 · 不采集数据 · 无需注册",
    webviewHint: "需要 Windows 10 1803 或更高版本",
    privacy: "本地运行，默认不联网。只有你主动提交诊断报告时才会发送。",
    copied: "地址已复制",
  },
  en: {
    badge: "No signup · Software only · Runs locally",
    title: "OCPP Integration Console",
    subtitle: "No hardware swap, no cloud. Verify every frame between your charger and platform on your own machine.",
    boundary: "No chargers built · No chargers sold · No site visits · No revenue cut",
    configTitle: "New test",
    mode: "Mode",
    modeCp: "Virtual charge point",
    modeCpHint: "Connect to your CSMS and simulate charger traffic",
    modeCsms: "Local mock CSMS",
    modeCsmsHint: "Let a real charger connect to this machine",
    version: "Protocol version",
    cpId: "Charge point ID",
    cpIdHint: "Usually matches the ID registered in your CSMS",
    port: "Local port",
    portHint: "Chargers connect to ws://127.0.0.1:<port>/<cpId>",
    csmsUrl: "CSMS URL (virtual CP)",
    csmsUrlHint: "Must be ws:// or wss://, typically wss://your-domain/ocpp/<cpId>",
    auth: "Basic auth (optional)",
    authUser: "Username",
    authPass: "Password",
    authHint: "For CSMS endpoints behind HTTP Basic Auth (SteVe, gateways)",
    device: "Device info (optional)",
    vendor: "Vendor", model: "Model", serial: "Serial", firmware: "Firmware",
    idTag: "ID tag", meterStart: "Meter start (Wh)", energy: "Energy (Wh)",
    create: "Create & connect", stop: "Stop session", running: "Running",
    statusIdle: "Not started", statusListening: "Listening for charger", statusConnected: "Connected",
    connectTo: "Charger connects to", copy: "Copy URL",
    connectHint: "Set the charger's CSMS URL to ws://127.0.0.1:<port>/<cpId>",
    smoke: "Run smoke test", smokeHint: "Send core messages in sequence and check responses",
    clear: "Clear log", export: "Export log", report: "Build diagnostic report",
    frames: "Frame log", all: "All", traffic: "Traffic", errors: "Errors", sys: "System",
    sent: "Sent", received: "Received",
    filter: "Filter action", search: "Search frames…",
    actions: "Manual actions", actionsHint: "Click to send one message and watch the response",
    csmsActions: "Send to charger", cpActions: "Charger reports",
    selfCheck: "Charger self-check", observed: "Observed", absent: "Not observed",
    noSession: "Create a session on the left first",
    emptyFrames: "No frames yet. Once connected, every frame sent and received shows up here in real time.",
    demoTitle: "Protocol works. Next: see the platform",
    demoDesc: "Connect this charger to our demo platform and see real traffic in the backend.",
    demoBtn: "View online demo",
    reportTitle: "Diagnostic report ready",
    reportDesc: "Redacted automatically: credentials masked, IDs obfuscated, URL params removed. Preview it, then decide whether to send.",
    preview: "Report preview", noteLabel: "Notes (optional)",
    email: "Email", company: "Company (optional)",
    submit: "Send to an engineer", skip: "Keep it locally",
    submitHint: "Usually same-day feedback on the exact cause. Your log won't be used for anything else. No marketing email.",
    submitted: "Received. We'll get back to you shortly.",
    wizardTitle: "10 seconds to set better defaults",
    wizardDesc: "Stored locally only. Change anytime in settings.",
    wScenario: "What do you mainly want to do?",
    wScenarioCsms: "Debug a real charger (local mock CSMS)",
    wScenarioCp: "Test my CSMS (virtual charge point)",
    wScenarioLearn: "Learn OCPP message flows",
    wVersion: "Which protocol do you use?",
    wDone: "Start using it",
    settings: "Preferences", about: "About", checkUpdate: "Check for updates",
    site: "Website",
    siteTitle: "Open the LinkChargeHub website in your browser",
    siteFail: "Couldn't launch your browser. The link was copied — paste it into a browser:",
    siteFailNoCopy: "Couldn't launch your browser. Please open this link manually:",
    updateNone: "You're on the latest version", updateFound: "New version available. Open download page?",
    smartHint: "Software only · Runs locally · No data collected · No signup",
    webviewHint: "Requires Windows 10 1803 or newer",
    privacy: "Runs locally with no network by default. Data is sent only when you submit a report.",
    copied: "URL copied",
  },
};

const LEADS_API = "https://linkchargehub.com/api/leads";
const UPDATE_URL = "https://linkchargehub.com/ocpp-tool/version.json";
const DOWNLOAD_URL = "https://linkchargehub.com/en/ocpp-tool/";
const SITE_URL: Record<Lang, string> = {
  zh: "https://linkchargehub.com/zh-cn/",
  en: "https://linkchargehub.com/en/",
};
const DEMO_URL = "https://linkchargehub.com/en/demo/";
const WIZARD_KEY = "lch_ocpp_wizard_v1";

// ---------------------------------------------------------------- 小工具
/** 默认语言跟随系统：中文环境用中文，其余一律英文。
 *  注意 navigator.languages 里可能混着 en-US 排第一，所以只认首选语言。 */
function systemLang(): Lang {
  const nav = (navigator.languages?.[0] || navigator.language || "en").toLowerCase();
  return nav.startsWith("zh") ? "zh" : "en";
}

/** 帧时间戳只取 HH:MM:SS.mmm，与官网日志列一致 */
function hhmmss(ts: string): string {
  if (!ts) return "";
  const t = ts.includes("T") ? ts.slice(11, 23) : ts;
  return t.replace("Z", "").slice(0, 12) || ts;
}

/** 折叠行右侧的一句话摘要 */
function preview(f: Frame): string {
  if (f.dir === "sys") return f.note || "";
  const src = f.frameType === 4 ? f.error : f.payload;
  if (src == null) return "";
  try {
    return typeof src === "string" ? src : JSON.stringify(src);
  } catch {
    return "";
  }
}

/** 展开后的完整内容 */
function fullBody(f: Frame): string {
  if (f.dir === "sys") return f.note || "";
  try {
    return JSON.stringify(
      f.frameType === 4 ? { id: f.id, error: f.error } : f.payload,
      null,
      2,
    );
  } catch {
    return "";
  }
}

// ---------------------------------------------------------------- App
export default function App() {
  const [lang, setLang] = useState<Lang>(systemLang);
  const s = T[lang];
  const siteUrl = SITE_URL[lang];
  const [wizard, setWizard] = useState<boolean>(() => !localStorage.getItem(WIZARD_KEY));
  const [wMode, setWMode] = useState<Mode>("csms");
  const [wVersion, setWVersion] = useState<Version>("1.6");

  const [mode, setMode] = useState<Mode>("csms");
  const [version, setVersion] = useState<Version>("1.6");
  const [cpId, setCpId] = useState("CP-SIM-0001");
  const [port, setPort] = useState(8888);
  const [csmsUrl, setCsmsUrl] = useState("ws://127.0.0.1:9000/ocpp");
  const [authUser, setAuthUser] = useState("");
  const [authPass, setAuthPass] = useState("");
  const [fuel, setFuel] = useState({ vendor: "LinkChargeHub", model: "Sim-AC-7kW", serial: "SN-SIM-0001", firmware: "1.0.0-sim", idTag: "04A1B2C3D4", meterStart: "0", energyWh: "1250" });

  const [session, setSession] = useState<SessionInfo | null>(null);
  const [frames, setFrames] = useState<Frame[]>([]);
  const [checks, setChecks] = useState<CheckItem[]>([]);
  const [actions, setActions] = useState<{ cp: ActionDef[]; csms: ActionDef[] }>({ cp: [], csms: [] });
  const [filter, setFilter] = useState<"all" | "traffic" | "errors" | "sys">("all");
  const [search, setSearch] = useState("");
  const [busy, setBusy] = useState(false);
  const [appVer, setAppVer] = useState("0.1.0");
  const [showReport, setShowReport] = useState(false);
  const [reportText, setReportText] = useState("");
  const [reportNote, setReportNote] = useState("");
  const [email, setEmail] = useState("");
  const [company, setCompany] = useState("");
  const [submitState, setSubmitState] = useState<"idle" | "sending" | "done" | "error">("idle");
  const [toast, setToast] = useState("");
  const logRef = useRef<HTMLDivElement>(null);

  const notify = useCallback((msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast(""), 3200);
  }, []);

  // 打开外部链接。绝不能用 .catch(() => {}) 静默吞掉——opener 插件被 ACL 的
  // URL scope 拒绝、或系统没注册默认浏览器时，用户只会觉得"点了没反应"。
  // 失败就把地址复制到剪贴板并明确提示，至少让人有路可走。
  const openExternal = useCallback(async (url: string) => {
    try {
      await openUrl(url);
    } catch {
      let copied = false;
      try {
        await navigator.clipboard.writeText(url);
        copied = true;
      } catch {}
      notify(`${copied ? s.siteFail : s.siteFailNoCopy} ${url}`);
    }
  }, [s, notify]);

  // 让 html[lang] 跟着界面语言走（影响字体选择与断行策略）
  useEffect(() => {
    document.documentElement.lang = lang === "zh" ? "zh-CN" : "en";
  }, [lang]);

  // 初始：应用版本 + 动作目录 + 偏好
  useEffect(() => {
    invoke<string>("app_version").then(setAppVer).catch(() => {});
    const raw = localStorage.getItem(WIZARD_KEY);
    if (raw) {
      try {
        const p = JSON.parse(raw);
        if (p.mode === "cp" || p.mode === "csms") setMode(p.mode);
        if (p.version === "1.6" || p.version === "2.0.1") setVersion(p.version);
        if (p.lang === "en" || p.lang === "zh") setLang(p.lang);
      } catch { /* ignore */ }
    }
  }, []);

  useEffect(() => {
    invoke<{ cp: ActionDef[]; csms: ActionDef[] }>("get_actions", { version })
      .then(setActions).catch(() => {});
  }, [version]);

  // 监听 Rust 事件
  useEffect(() => {
    let un1: (() => void) | undefined;
    let un2: (() => void) | undefined;
    (async () => {
      un1 = await listen<{ sessionId: string; frames: Frame[] }>("frames-updated", (e) => {
        if (session && e.payload.sessionId !== session.id) return;
        setFrames(e.payload.frames);
      });
      un2 = await listen<{ sessionId: string; info: SessionInfo }>("session-updated", (e) => {
        setSession(e.payload.info);
      });
    })();
    return () => { un1?.(); un2?.(); };
  }, [session?.id]);

  useEffect(() => {
    const el = logRef.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [frames]);

  const finishWizard = () => {
    localStorage.setItem(WIZARD_KEY, JSON.stringify({ mode: wMode, version: wVersion, lang }));
    setMode(wMode); setVersion(wVersion); setWizard(false);
  };

  const doCreate = async () => {
    setBusy(true);
    try {
      const r = await invoke<{ info: SessionInfo }>("create_session", {
        mode, version, cpId, port, csmsUrl, authUser, authPass,
        fuelPatch: {
          vendor: fuel.vendor, model: fuel.model, serial: fuel.serial,
          firmware: fuel.firmware, idTag: fuel.idTag,
          meterStart: Number(fuel.meterStart) || 0,
          energyWh: Number(fuel.energyWh) || 0,
        },
      });
      await invoke("start_session", { id: r.info.id });
      setSession({ ...r.info, connected: false });
      setFrames([]); setChecks([]);
      notify(s.badge);
    } catch (e) { notify(String(e)); }
    finally { setBusy(false); }
  };

  const doStop = async () => {
    if (!session) return;
    try { await invoke("stop_session", { id: session.id }); notify(s.statusIdle); }
    catch (e) { notify(String(e)); }
  };

  const doSmoke = async () => {
    if (!session) return notify(s.noSession);
    setBusy(true);
    try {
      const seq = mode === "cp"
        ? ["BootNotification", "Heartbeat", "Authorize", version === "1.6" ? "StartTransaction" : "TransactionEvent:Started"]
        : ["BootNotification", "Heartbeat", "StatusNotification"];
      for (const key of seq) {
        if (mode === "cp") await invoke("send_cp_call", { id: session.id, key });
        else await invoke("send_csms_call", { id: session.id, key });
        await new Promise((r) => setTimeout(r, 260));
      }
      const c = await invoke<CheckItem[]>("self_check", { id: session.id });
      setChecks(c);
      notify(c.every((x) => x.seen) ? (lang === "zh" ? "冒烟测试全部通过" : "Smoke test passed") : (lang === "zh" ? "部分步骤未完成，请看自检结果" : "Some steps incomplete"));
    } catch (e) { notify(String(e)); }
    finally { setBusy(false); }
  };

  const doAction = async (key: string) => {
    if (!session) return notify(s.noSession);
    try {
      if (mode === "cp") await invoke("send_cp_call", { id: session.id, key });
      else await invoke("send_csms_call", { id: session.id, key });
    } catch (e) { notify(String(e)); }
  };

  const doExport = async () => {
    if (!session) return;
    try {
      const path = await save({
        defaultPath: `ocpp-log-${Date.now()}.json`,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (!path) return;
      const { writeTextFile } = await import("@tauri-apps/plugin-fs");
      await writeTextFile(path, JSON.stringify(frames, null, 2));
      notify(lang === "zh" ? "日志已导出" : "Log exported");
    } catch { notify(lang === "zh" ? "导出失败，请检查文件权限" : "Export failed"); }
  };

  const doReport = async () => {
    if (!session) return;
    try {
      const text = await invoke<string>("build_report", { id: session.id, note: reportNote });
      setReportText(text); setShowReport(true); setSubmitState("idle");
    } catch (e) { notify(String(e)); }
  };

  const doSubmit = async () => {
    if (!email.trim()) return notify(lang === "zh" ? "请填写邮箱" : "Email required");
    setSubmitState("sending");
    try {
      const res = await fetch(LEADS_API, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          source: "tool_diagnostic", lang: lang === "zh" ? "zh-cn" : "en",
          name: "", company: company.trim(), phone: "", email: email.trim(),
          message: reportText, protocol: version, tool_version: appVer,
          failure_step: checks.find((c) => !c.seen)?.action || "",
        }),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      setSubmitState("done"); notify(s.submitted);
    } catch { setSubmitState("error"); notify(lang === "zh" ? "发送失败，请检查网络" : "Send failed"); }
  };

  const doCheckUpdate = async () => {
    try {
      const res = await fetch(UPDATE_URL, { cache: "no-store" });
      if (!res.ok) throw new Error();
      const data = await res.json();
      if (data.version && data.version !== appVer) {
        if (window.confirm(s.updateFound)) await openExternal(data.url || DOWNLOAD_URL);
      } else notify(s.updateNone);
    } catch { notify(s.updateNone); }
  };

  const copyEndpoint = async () => {
    if (!session) return;
    try {
      await navigator.clipboard.writeText(`ws://127.0.0.1:${session.port}/${session.cpId}`);
      notify(s.copied);
    } catch { /* ignore */ }
  };

  const visibleFrames = useMemo(() => frames.filter((f) => {
    if (filter === "traffic" && f.dir === "sys") return false;
    if (filter === "errors" && f.frameType !== 4) return false;
    if (filter === "sys" && f.dir !== "sys") return false;
    if (search && !JSON.stringify(f).toLowerCase().includes(search.toLowerCase())) return false;
    return true;
  }), [frames, filter, search]);

  const sentCount = useMemo(() => frames.filter((f) => f.dir === "out").length, [frames]);
  const recvCount = useMemo(() => frames.filter((f) => f.dir === "in").length, [frames]);
  const errCount = useMemo(() => frames.filter((f) => f.frameType === 4).length, [frames]);
  const allPass = checks.length > 0 && checks.every((c) => c.seen);

  const pillClass = !session ? "" : session.connected ? "connected" : "connecting";
  const pillText = !session ? "IDLE" : session.connected ? "ONLINE" : "LISTENING";
  const statusText = !session ? s.statusIdle : session.connected ? s.statusConnected : s.statusListening;

  return (
    <div className="app">
      {/* ================= 顶栏 ================= */}
      <header className="topbar">
        <div
          className="brand brand-link"
          role="button"
          tabIndex={0}
          title={s.siteTitle}
          onClick={() => openExternal(siteUrl)}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") { e.preventDefault(); openExternal(siteUrl); }
          }}
        >
          <img src={logoUrl} alt="LinkChargeHub" width={34} height={34} />
          <div className="brand-text">
            <strong className="brand-name">{s.title}</strong>
            <small className="brand-sub">LinkChargeHub</small>
          </div>
        </div>
        <div className="topbar-right">
          <button className="link-btn" onClick={() => openExternal(siteUrl)} title={s.siteTitle}>
            {s.site} ↗
          </button>
          <button className="link-btn" onClick={doCheckUpdate}>{s.checkUpdate}</button>
          <span className="topbar-sep" />
          <button
            className="link-btn"
            onClick={() => {
              const next: Lang = lang === "zh" ? "en" : "zh";
              setLang(next);
              localStorage.setItem(WIZARD_KEY, JSON.stringify({ mode, version, lang: next }));
            }}
          >
            {lang === "zh" ? "EN" : "中文"}
          </button>
        </div>
      </header>

      <div className="boundary">{s.boundary}</div>

      {/* ================= 主体 ================= */}
      <div className="main">
        {/* ---------- 左：配置 ---------- */}
        <section className="oct-card config">
          <div className="oct-card-head">
            <h2>{s.configTitle}</h2>
            {session && (
              <button className="oct-btn danger sm" onClick={doStop} type="button">{s.stop}</button>
            )}
          </div>
          <div className="oct-card-body">
            <div className="oct-field">
              <span className="oct-label">{s.mode}</span>
              <div className="oct-seg" role="group">
                <button type="button" className={mode === "cp" ? "on" : ""} onClick={() => setMode("cp")}>
                  {s.modeCp}
                </button>
                <button type="button" className={mode === "csms" ? "on" : ""} onClick={() => setMode("csms")}>
                  {s.modeCsms}
                </button>
              </div>
              <p className="oct-hint">{mode === "cp" ? s.modeCpHint : s.modeCsmsHint}</p>
            </div>

            <div className="oct-field">
              <span className="oct-label">{s.version}</span>
              <div className="oct-seg" role="group">
                {(["1.6", "2.0.1"] as Version[]).map((v) => (
                  <button key={v} type="button" className={version === v ? "on" : ""} onClick={() => setVersion(v)}>
                    OCPP {v}{v === "1.6" ? "J" : ""}
                  </button>
                ))}
              </div>
            </div>

            <div className="oct-field">
              <label className="oct-label" htmlFor="cp-id">
                {s.cpId}<span className="req">*</span>
              </label>
              <input id="cp-id" className="oct-input mono" value={cpId} onChange={(e) => setCpId(e.target.value)} />
              <p className="oct-hint">{s.cpIdHint}</p>
            </div>

            {mode === "cp" ? (
              <div className="oct-field">
                <label className="oct-label" htmlFor="csms-url">
                  {s.csmsUrl}<span className="req">*</span>
                </label>
                <input id="csms-url" className="oct-input mono" value={csmsUrl} onChange={(e) => setCsmsUrl(e.target.value)} />
                <p className="oct-hint">{s.csmsUrlHint}</p>
              </div>
            ) : (
              <div className="oct-field">
                <label className="oct-label" htmlFor="port">
                  {s.port}<span className="req">*</span>
                </label>
                <input id="port" className="oct-input mono" type="number" value={port} onChange={(e) => setPort(Number(e.target.value))} />
                <p className="oct-hint">{s.portHint}</p>
              </div>
            )}

            {mode === "cp" && (
              <details className="oct-collapse">
                <summary>{s.auth}</summary>
                <div className="oct-row">
                  <div className="oct-field" style={{ marginTop: 0 }}>
                    <label className="oct-label" htmlFor="auth-user">{s.authUser}</label>
                    <input
                      id="auth-user"
                      className="oct-input"
                      autoComplete="off"
                      value={authUser}
                      onChange={(e) => setAuthUser(e.target.value)}
                    />
                  </div>
                  <div className="oct-field" style={{ marginTop: 0 }}>
                    <label className="oct-label" htmlFor="auth-pass">{s.authPass}</label>
                    <input
                      id="auth-pass"
                      className="oct-input"
                      type="password"
                      autoComplete="new-password"
                      value={authPass}
                      onChange={(e) => setAuthPass(e.target.value)}
                    />
                  </div>
                </div>
                <p className="oct-hint" style={{ marginTop: 10 }}>{s.authHint}</p>
              </details>
            )}

            <details className="oct-collapse">
              <summary>{s.device}</summary>
              <div className="oct-row">
                {([
                  ["vendor", s.vendor], ["model", s.model],
                  ["serial", s.serial], ["firmware", s.firmware],
                  ["idTag", s.idTag], ["meterStart", s.meterStart],
                  ["energyWh", s.energy],
                ] as const).map(([k, label]) => (
                  <div className="oct-field" key={k} style={{ marginTop: 0 }}>
                    <label className="oct-label" htmlFor={`fuel-${k}`}>{label}</label>
                    <input
                      id={`fuel-${k}`}
                      className="oct-input"
                      value={(fuel as any)[k]}
                      onChange={(e) => setFuel({ ...fuel, [k]: e.target.value })}
                    />
                  </div>
                ))}
              </div>
            </details>

            {!session && (
              <button className="oct-btn primary block" disabled={busy} onClick={doCreate} type="button">
                {busy ? "…" : s.create}
              </button>
            )}

            {session && (
              <>
                <div className="oct-connect-box">
                  <span className="k">{s.connectTo}</span>
                  <code>ws://127.0.0.1:{session.port}/{session.cpId}</code>
                  <button className="oct-btn sm" style={{ marginTop: 8 }} onClick={copyEndpoint} type="button">
                    {s.copy}
                  </button>
                  {mode === "csms" && !session.connected && <p className="oct-hint">{s.connectHint}</p>}
                </div>
                <div className="oct-statrow">
                  <div><span>{s.sent}</span><b>{sentCount}</b></div>
                  <div><span>{s.received}</span><b>{recvCount}</b></div>
                  <div><span>{s.errors}</span><b>{errCount}</b></div>
                </div>
              </>
            )}

            <p className="oct-privacy">{s.privacy}</p>
          </div>
        </section>

        {/* ---------- 右：状态 / 工具 / 日志 ---------- */}
        <section className="oct-card work">
          <div className="oct-status">
            <span className={`oct-pill ${pillClass}`} title={statusText}>
              <span className="dot" />
              {pillText}
            </span>
            <div className="oct-meta">
              {session ? (
                <>
                  <span>{session.version === "2.0.1" ? "OCPP 2.0.1" : "OCPP 1.6J"}</span>
                  <span><b>{session.cpId}</b></span>
                  <span>{session.mode === "cp" ? s.modeCp : s.modeCsms}</span>
                </>
              ) : (
                <span>—</span>
              )}
            </div>
            <span className="oct-spacer" />
            {busy && <span className="oct-pill connecting">{s.running}</span>}
          </div>

          <div className="oct-toolbar">
            <button className="oct-btn primary sm" disabled={!session || busy} onClick={doSmoke} type="button" title={s.smokeHint}>
              {s.smoke}
            </button>
            <button className="oct-btn sm" disabled={!frames.length} onClick={() => setFrames([])} type="button">
              {s.clear}
            </button>
            <button className="oct-btn sm" disabled={!frames.length} onClick={doExport} type="button">
              {s.export}
            </button>
            <button className="oct-btn accent sm" disabled={!session} onClick={doReport} type="button">
              {s.report}
            </button>
            <span className="oct-spacer" />
            <input
              className="oct-input oct-search"
              placeholder={s.search}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
            />
          </div>

          {/* 自检结果 */}
          {checks.length > 0 && (
            <div className="oct-steps">
              <div className="oct-steps-head">{s.selfCheck}</div>
              {checks.map((c) => (
                <div className={`oct-step ${c.seen ? "pass" : ""}`} key={c.action}>
                  <span className="mark">{c.seen ? "✓" : "–"}</span>
                  <div className="txt">
                    <div className="t">{c.action}</div>
                    <div className="d">{c.seen ? s.observed : s.absent}</div>
                  </div>
                </div>
              ))}
            </div>
          )}

          {/* 通过后接演示平台 */}
          {allPass && (
            <div className="oct-demo-cta">
              <div className="oct-demo-txt">
                <strong>{s.demoTitle}</strong>
                <p>{s.demoDesc}</p>
              </div>
              <button className="oct-btn primary sm" onClick={() => openExternal(DEMO_URL)} type="button">
                {s.demoBtn} ↗
              </button>
            </div>
          )}

          <div className="oct-logbar">
            <strong>{s.frames}</strong>
            <span className="oct-filter count">{visibleFrames.length}</span>
            <span className="oct-spacer" />
            {(["all", "traffic", "errors", "sys"] as const).map((k) => (
              <button
                key={k}
                type="button"
                className={`oct-filter ${filter === k ? "on" : ""}`}
                onClick={() => setFilter(k)}
              >
                {s[k]}
              </button>
            ))}
          </div>

          <div className="oct-log" ref={logRef}>
            {visibleFrames.length === 0 && (
              <div className="oct-empty">{session ? s.emptyFrames : s.noSession}</div>
            )}
            {visibleFrames.map((f) => (
              <details className={`oct-line ${f.frameType === 4 ? "err" : ""}`} key={f.seq}>
                <summary>
                  <span className="ts">{hhmmss(f.ts)}</span>
                  <span className={`dir ${f.dir}`}>
                    {f.dir === "in" ? "↓" : f.dir === "out" ? "↑" : "•"}
                  </span>
                  <span className="act">{f.action || (f.dir === "sys" ? "system" : "—")}</span>
                  {f.frameType != null && (
                    <span className="tname">
                      {f.frameType === 2 ? "CALL" : f.frameType === 3 ? "RESULT" : "ERROR"}
                    </span>
                  )}
                  <span className={`prev ${f.frameType === 4 ? "badge-err" : ""}`}>{preview(f)}</span>
                </summary>
                <div className="body">{fullBody(f)}</div>
              </details>
            ))}
          </div>

          {/* 手动指令 */}
          <details className="oct-manual">
            <summary>{s.actions} — {s.actionsHint}</summary>
            <div className="oct-chips">
              {(mode === "csms" ? actions.csms : actions.cp).map((a) => (
                <button
                  key={a.key}
                  className="oct-btn sm"
                  title={a.hint}
                  disabled={!session?.connected}
                  onClick={() => doAction(a.key)}
                  type="button"
                >
                  {a.label}
                </button>
              ))}
            </div>
          </details>
        </section>
      </div>

      {/* ================= 底栏 ================= */}
      <footer className="footer">
        <div className="footer-group">
          <span>{s.badge}</span>
          <span className="footer-dot" />
          <button
            className="footer-link"
            onClick={() => openExternal(siteUrl)}
            title={s.siteTitle}
            type="button"
          >
            linkchargehub.com ↗
          </button>
        </div>
        <div className="footer-group">
          <span>{s.webviewHint}</span>
          <span className="footer-dot" />
          <span className="ver">v{appVer}</span>
        </div>
      </footer>

      {/* ================= 首次启动向导 ================= */}
      {wizard && (
        <div className="modal-mask">
          <div className="modal">
            <h2>{s.wizardTitle}</h2>
            <p className="sub">{s.wizardDesc}</p>
            <h3>{s.wScenario}</h3>
            <div className="wizard-opts">
              <button className={wMode === "csms" ? "on" : ""} onClick={() => setWMode("csms")} type="button">
                {s.wScenarioCsms}
              </button>
              <button className={wMode === "cp" ? "on" : ""} onClick={() => setWMode("cp")} type="button">
                {s.wScenarioCp}
              </button>
            </div>
            <h3>{s.wVersion}</h3>
            <div className="oct-seg">
              {(["1.6", "2.0.1"] as Version[]).map((v) => (
                <button key={v} type="button" className={wVersion === v ? "on" : ""} onClick={() => setWVersion(v)}>
                  OCPP {v}{v === "1.6" ? "J" : ""}
                </button>
              ))}
            </div>
            <button className="oct-btn primary block" onClick={finishWizard} type="button">{s.wDone}</button>
          </div>
        </div>
      )}

      {/* ================= 诊断报告 / 留资 ================= */}
      {showReport && (
        <div className="modal-mask" onClick={() => setShowReport(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()} style={{ width: 560 }}>
            <h2>{s.reportTitle}</h2>
            <p className="sub">{s.reportDesc}</p>
            <details>
              <summary>{s.preview}</summary>
              <pre>{reportText}</pre>
            </details>
            <div className="oct-field">
              <label className="oct-label" htmlFor="report-note">{s.noteLabel}</label>
              <textarea
                id="report-note"
                className="oct-textarea"
                value={reportNote}
                onChange={(e) => setReportNote(e.target.value)}
                rows={2}
              />
            </div>
            {submitState === "done" ? (
              <div className="done" style={{ marginTop: 14 }}>{s.submitted}</div>
            ) : (
              <>
                <div className="row">
                  <div className="oct-field">
                    <label className="oct-label" htmlFor="report-email">{s.email}</label>
                    <input id="report-email" className="oct-input" type="email" value={email} onChange={(e) => setEmail(e.target.value)} />
                  </div>
                  <div className="oct-field">
                    <label className="oct-label" htmlFor="report-company">{s.company}</label>
                    <input id="report-company" className="oct-input" value={company} onChange={(e) => setCompany(e.target.value)} />
                  </div>
                </div>
                <button className="oct-btn primary block" disabled={submitState === "sending"} onClick={doSubmit} type="button">
                  {submitState === "sending" ? "…" : s.submit}
                </button>
                <button className="skip" onClick={() => setShowReport(false)} type="button">{s.skip}</button>
                <p className="hint">{s.submitHint}</p>
              </>
            )}
          </div>
        </div>
      )}

      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
