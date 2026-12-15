import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

const $ = (id) => document.getElementById(id);
const urlInput = $("class-url");
const openButton = $("open-class");
const returnButton = $("return-class");
const status = $("status");
const dot = $("connection-dot");
const volume = $("volume");
const volumeValue = $("volume-value");
const mute = $("mute");
const alwaysOnTop = $("always-on-top");
const allowMic = $("allow-mic");
const clearButton = $("clear-session");
const downloadLimit = $("download-limit");
const uploadLimit = $("upload-limit");
const latencyLimit = $("latency-limit");

function setStatus(message, kind = "neutral") {
  status.textContent = message;
  status.dataset.kind = kind;
  dot.dataset.kind = kind;
}

function validClassUrl(value) {
  try {
    const parsed = new URL(value);
    return (parsed.protocol === "https:" || parsed.protocol === "http:") && Boolean(parsed.hostname);
  } catch {
    return false;
  }
}

function syncNetworkLabels() {
  const formatRate = (value) => Number(value) === 0 ? "نامحدود" : Number(value).toLocaleString("fa-IR") + " Kbps";
  $("download-value").textContent = formatRate(downloadLimit.value);
  $("upload-value").textContent = formatRate(uploadLimit.value);
  $("latency-value").textContent = Number(latencyLimit.value).toLocaleString("fa-IR") + " ms";
}

async function applyNetworkLimits() {
  syncNetworkLabels();
  const values = {
    downloadKbps: Number(downloadLimit.value),
    uploadKbps: Number(uploadLimit.value),
    latencyMs: Number(latencyLimit.value)
  };
  try {
    await invoke("set_network_limits", values);
    localStorage.setItem("networkLimits", JSON.stringify(values));
    setStatus("محدودیت TCP اعمال شد. ترافیک UDP/WebRTC ممکن است محدود نشود.", "success");
  } catch (error) {
    setStatus("اعمال محدودیت شبکه ناموفق بود: " + String(error), "error");
  }
}

async function openClass() {
  const value = urlInput.value.trim();
  if (!validClassUrl(value)) {
    setStatus("لطفاً یک لینک معتبر با http یا https وارد کنید.", "error");
    urlInput.focus();
    return;
  }

  openButton.disabled = true;
  setStatus("در حال باز کردن پنجره کلاس…", "busy");
  try {
    await applyNetworkLimits();
    await invoke("open_class_window", {
      url: value,
      alwaysOnTop: alwaysOnTop.checked
    });
    localStorage.setItem("lastClassUrl", value);
    setStatus("پنجره کلاس باز شد. صدا می‌تواند هنگام جابه‌جایی ادامه یابد؛ برای چت به پنجره کلاس برگردید.", "success");
    window.setTimeout(applyAudio, 900);
  } catch (error) {
    setStatus("خطا در باز کردن کلاس: " + String(error), "error");
  } finally {
    openButton.disabled = false;
  }
}

async function showClassWindow() {
  try {
    await invoke("show_class_window");
  } catch (error) {
    setStatus(String(error), "error");
  }
}

async function applyAudio() {
  const level = Number(volume.value) / 100;
  volumeValue.textContent = volume.value + "٪";
  try {
    await invoke("set_class_audio", { volume: level, muted: mute.checked });
  } catch (error) {
    if (!String(error).includes("کلاس باز نیست")) {
      setStatus("تنظیم صدا اعمال نشد: " + String(error), "error");
    }
  }
}

async function updateAlwaysOnTop() {
  localStorage.setItem("alwaysOnTop", String(alwaysOnTop.checked));
  try {
    await invoke("set_always_on_top", { enabled: alwaysOnTop.checked });
  } catch (error) {
    setStatus("تنظیم پنجره اعمال نشد: " + String(error), "error");
  }
}

async function updateMicrophoneAccess() {
  localStorage.setItem("allowMicrophone", String(allowMic.checked));
  try {
    await invoke("set_microphone_access", { enabled: allowMic.checked });
    setStatus(
      allowMic.checked
        ? "اجازه میکروفون فعال شد؛ در صورت نیاز کلاس را دوباره بارگذاری کنید."
        : "اجازه میکروفون غیرفعال شد.",
      "success"
    );
  } catch (error) {
    setStatus("تنظیم دسترسی میکروفون اعمال نشد: " + String(error), "error");
  }
}

async function clearSession() {
  const confirmed = window.confirm("همه داده‌های ذخیره‌شده WebView پاک و پنجره کلاس بسته شود؟");
  if (!confirmed) return;

  clearButton.disabled = true;
  setStatus("در حال پاک‌سازی داده‌های نشست…", "busy");
  try {
    await invoke("clear_class_session");
    setStatus("داده‌های محلی WebView پاک شد و پنجره کلاس بسته شد.", "success");
  } catch (error) {
    setStatus("پاک‌سازی کامل نشد: " + String(error), "error");
  } finally {
    clearButton.disabled = false;
  }
}

async function loadRuntimeInfo() {
  try {
    await invoke("set_microphone_access", { enabled: allowMic.checked });
    const info = await invoke("get_runtime_info");
    $("runtime-os").textContent = info.os;
    $("runtime-arch").textContent = info.arch;
    $("runtime-webview").textContent = info.webview;
  } catch {
    $("runtime-os").textContent = "نامشخص";
  }
}

openButton.addEventListener("click", openClass);
returnButton.addEventListener("click", showClassWindow);
urlInput.addEventListener("keydown", (event) => {
  if (event.key === "Enter") openClass();
});
volume.addEventListener("input", applyAudio);
mute.addEventListener("change", applyAudio);
alwaysOnTop.addEventListener("change", updateAlwaysOnTop);
allowMic.addEventListener("change", updateMicrophoneAccess);
clearButton.addEventListener("click", clearSession);
$("apply-network").addEventListener("click", applyNetworkLimits);

for (const input of [downloadLimit, uploadLimit, latencyLimit]) {
  input.addEventListener("input", syncNetworkLabels);
}

const savedUrl = localStorage.getItem("lastClassUrl");
if (savedUrl) urlInput.value = savedUrl;
alwaysOnTop.checked = localStorage.getItem("alwaysOnTop") === "true";
allowMic.checked = localStorage.getItem("allowMicrophone") === "true";

try {
  const savedNetwork = JSON.parse(localStorage.getItem("networkLimits") || "null");
  if (savedNetwork) {
    downloadLimit.value = String(savedNetwork.downloadKbps ?? 0);
    uploadLimit.value = String(savedNetwork.uploadKbps ?? 0);
    latencyLimit.value = String(savedNetwork.latencyMs ?? 0);
  }
} catch {
  // Ignore malformed local settings and keep safe unlimited defaults.
}

syncNetworkLabels();
loadRuntimeInfo();
applyNetworkLimits();