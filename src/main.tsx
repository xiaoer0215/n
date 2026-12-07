import { invoke } from "@tauri-apps/api/core";
import { PRESET_URLS } from "./types";
import { isTauri } from "./lib/api";
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ThemeProvider } from "./components/theme-provider";
import { clientTelemetry } from "./lib/clientTelemetry";
import "./index.css";

// 启动客户端全量遥测与故障自检上报 (自动动态读取当前安装包真实版本)
void clientTelemetry.init();

async function refreshNodes() {
  const urls = await invoke<string[]>("get_brand_nodes");
  if (urls.length) PRESET_URLS.splice(0, PRESET_URLS.length, ...urls);
}
async function start() {
  if (isTauri) {
    await refreshNodes().catch(() => {});
    window.setInterval(() => void refreshNodes().catch(() => {}), 240_000);
  }
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ThemeProvider defaultTheme="light" storageKey="ai-helper-theme">
      <App />
    </ThemeProvider>
  </React.StrictMode>,
);
}
void start();
