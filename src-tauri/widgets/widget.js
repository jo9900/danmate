"use strict";

const MAX_CHAT_ROWS = 40;
const MAX_QUEUED_ALERTS = 20;
// Viewers who enter within this time share one line, so a busy room cannot push chat out.
const ENTER_MERGE_MS = 2000;
const ALERT_VISIBLE_MS = 4000;
const ALERT_LEAVE_MS = 240;
const ALERT_GAP_MS = 200;
const DEFAULT_LANGUAGE = "zh-CN";
const MODES = ["chat", "alerts", "goal", "all"];

// The only fixed words on the widgets. Everything else comes from the live room.
const WORDS = {
  "zh-CN": {
    giftHeading: "感谢投喂",
    guardHeading: "欢迎上舰",
    followHeading: "新的关注",
    sent: "赠送",
    followed: "关注了直播间",
    entered: "进入直播间",
    enteredWithOthers: (others) => `等 ${others} 人进入直播间`,
    guard: { 1: "总督", 2: "提督", 3: "舰长" },
    months: "个月",
    moveHint: "拖动移动位置",
  },
  "zh-TW": {
    giftHeading: "感謝投餵",
    guardHeading: "歡迎上艦",
    followHeading: "新的關注",
    sent: "贈送",
    followed: "關注了直播間",
    entered: "進入直播間",
    enteredWithOthers: (others) => `等 ${others} 人進入直播間`,
    guard: { 1: "總督", 2: "提督", 3: "艦長" },
    months: "個月",
    moveHint: "拖曳移動位置",
  },
};

const pathMode = window.location.pathname.split("/").pop();
const mode = MODES.includes(pathMode) ? pathMode : "all";
const isOverlay = new URLSearchParams(window.location.search).has("overlay");

const elements = {
  chat: document.getElementById("chat"),
  chatRows: document.getElementById("chat-rows"),
  alert: document.getElementById("alert"),
  alertHeading: document.getElementById("alert-heading"),
  alertUser: document.getElementById("alert-user"),
  alertDetail: document.getElementById("alert-detail"),
  goal: document.getElementById("goal"),
  goalLabel: document.getElementById("goal-label"),
  goalNumbers: document.getElementById("goal-numbers"),
  moveHandle: document.getElementById("move-handle"),
};

let config = null;
const alertQueue = [];
let isAlertShowing = false;
// At most one "entered" line is on screen; a newer one replaces it.
let enterRow = null;
let waitingEnters = [];
let enterTimer = null;
let lastEnterShownAt = 0;

function words() {
  return WORDS[config?.language] ?? WORDS[DEFAULT_LANGUAGE];
}

function hasPart(part) {
  return mode === "all" || mode === part;
}

function formatPrice(priceCny) {
  return `¥${Number(priceCny.toFixed(2))}`;
}

function giftText(event) {
  return `${event.giftName} ×${event.count}`;
}

function guardText(event) {
  const level = words().guard[event.level] ?? "";
  return event.months > 1 ? `${level} ${event.months}${words().months}` : level;
}

function span(className, text) {
  const node = document.createElement("span");
  node.className = className;
  node.textContent = text;
  return node;
}

function renderChatVisibility() {
  const hasRows = elements.chatRows.childElementCount > 0;
  elements.chat.hidden = !(hasPart("chat") && config.showChat && hasRows);
}

function appendChatRow(className, parts) {
  const row = document.createElement("li");
  row.className = `chat-row ${className}`.trim();
  row.append(...parts);
  elements.chatRows.append(row);
  while (elements.chatRows.childElementCount > MAX_CHAT_ROWS) {
    elements.chatRows.firstElementChild.remove();
  }
  renderChatVisibility();
  return row;
}

function clearEnters() {
  window.clearTimeout(enterTimer);
  enterTimer = null;
  waitingEnters = [];
  enterRow?.remove();
  enterRow = null;
  if (config) renderChatVisibility();
}

function showWaitingEnters() {
  enterTimer = null;
  if (waitingEnters.length === 0) return;
  const latest = waitingEnters[waitingEnters.length - 1];
  const others = waitingEnters.length - 1;
  waitingEnters = [];
  lastEnterShownAt = Date.now();
  enterRow?.remove();
  const text = others > 0 ? words().enteredWithOthers(others) : words().entered;
  enterRow = appendChatRow("is-quiet", [span("chat-name", latest), span("chat-text", text)]);
}

function queueEnter(event) {
  waitingEnters.push(event.user);
  if (enterTimer !== null) return;
  const wait = Math.max(0, ENTER_MERGE_MS - (Date.now() - lastEnterShownAt));
  enterTimer = window.setTimeout(showWaitingEnters, wait);
}

function chatRowFor(event) {
  const name = span("chat-name", event.user);
  switch (event.kind) {
    case "chat":
      return { className: "", parts: [name, span("chat-text", event.text)] };
    case "superChat":
      if (!config.showSuperChat) return null;
      return {
        className: "is-super",
        parts: [span("chat-price", formatPrice(event.priceCny)), name, span("chat-text", event.text)],
      };
    case "gift":
      return { className: "is-accent", parts: [name, span("chat-text", `${words().sent} ${giftText(event)}`)] };
    case "guard":
      return { className: "is-accent", parts: [name, span("chat-text", guardText(event))] };
    default:
      return null;
  }
}

function alertFor(event) {
  switch (event.kind) {
    case "gift":
      return { heading: words().giftHeading, user: event.user, detail: giftText(event) };
    case "guard":
      return { heading: words().guardHeading, user: event.user, detail: guardText(event) };
    case "follow":
      if (!config.showFollow) return null;
      return { heading: words().followHeading, user: event.user, detail: words().followed };
    default:
      return null;
  }
}

function hideAlert() {
  elements.alert.classList.add("is-leaving");
  window.setTimeout(() => {
    elements.alert.hidden = true;
    elements.alert.classList.remove("is-leaving");
    isAlertShowing = false;
    window.setTimeout(showNextAlert, ALERT_GAP_MS);
  }, ALERT_LEAVE_MS);
}

function showNextAlert() {
  if (isAlertShowing) return;
  const next = alertQueue.shift();
  if (!next) return;
  isAlertShowing = true;
  elements.alertHeading.textContent = next.heading;
  elements.alertUser.textContent = next.user;
  elements.alertDetail.textContent = next.detail;
  elements.alert.hidden = false;
  window.setTimeout(hideAlert, ALERT_VISIBLE_MS);
}

function queueAlert(alert) {
  if (alertQueue.length >= MAX_QUEUED_ALERTS) alertQueue.shift();
  alertQueue.push(alert);
  showNextAlert();
}

function handleLiveEvent(event) {
  if (!config) return;
  if (hasPart("chat") && config.showChat && config.showEnter && event.kind === "enter") {
    queueEnter(event);
    return;
  }
  if (hasPart("chat") && config.showChat) {
    const row = chatRowFor(event);
    if (row) appendChatRow(row.className, row.parts);
  }
  if (hasPart("alerts") && config.showAlerts) {
    const alert = alertFor(event);
    if (alert) queueAlert(alert);
  }
}

function renderGoal() {
  const goal = config.goal;
  const isShown = hasPart("goal") && config.showGoal && goal !== null;
  elements.goal.hidden = !isShown;
  if (!isShown) return;
  const ratio = goal.target > 0 ? Math.min(Math.max(goal.current / goal.target, 0), 1) : 0;
  elements.goalLabel.textContent = goal.label;
  elements.goalNumbers.textContent = `${goal.current} / ${goal.target}`;
  document.documentElement.style.setProperty("--goal-progress", `${ratio * 100}%`);
}

function applyConfig(nextConfig) {
  config = nextConfig;
  const root = document.documentElement;
  root.lang = config.language;
  root.style.setProperty("--backing-alpha", String(Math.min(Math.max(config.opacity, 0), 100) / 100));
  root.style.setProperty("--font-size", `${config.fontSize}px`);
  renderChatVisibility();
  elements.moveHandle.textContent = words().moveHint;
  if (!config.showAlerts) alertQueue.length = 0;
  if (!config.showChat || !config.showEnter) clearEnters();
  renderGoal();
}

function applyOverlayLock(state) {
  elements.moveHandle.hidden = state.locked;
}

function start() {
  document.body.classList.add(`mode-${mode}`);
  // One connection per page: a browser allows six to this server, shared by all widget pages.
  const source = new EventSource("/stream");
  source.addEventListener("config", (message) => applyConfig(JSON.parse(message.data)));
  if (isOverlay) {
    source.addEventListener("overlay", (message) => applyOverlayLock(JSON.parse(message.data)));
  }
  source.onmessage = (message) => handleLiveEvent(JSON.parse(message.data));
}

start();
