import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { computed, ref } from "vue";

export const UPDATE_STATUSES = [
  "idle",
  "available",
  "downloading",
  "downloaded",
  "installing",
  "error",
];

const status = ref("idle");
const errorMessage = ref("");
const currentVersion = ref("");
const newVersion = ref("");
const downloadedBytes = ref(0);
const totalBytes = ref(0);

let update = null;
let initialized = false;

function isTauriRuntime() {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function onDownloadEvent(event) {
  if (event.event === "Started") {
    totalBytes.value = event.data.contentLength ?? 0;
  } else if (event.event === "Progress") {
    downloadedBytes.value += event.data.chunkLength;
  }
}

function toErrorMessage(error, fallback) {
  if (error instanceof Error && error.message) return error.message;
  if (typeof error === "string" && error.trim()) return error;
  return fallback;
}

// Singleton updater state for the settings-window update banner.
//
// Flow: a silent background check runs shortly after launch. When an update is
// found, a compact card offers the download with live progress. After the
// download finishes, the user confirms to install and restart. Dismissing at
// any point keeps the current version; the offer returns on the next launch.
export function useUpdater() {
  async function initialize(delayMs = 3000) {
    if (initialized || !isTauriRuntime()) {
      return;
    }
    initialized = true;
    setTimeout(() => {
      runCheck();
    }, delayMs);
  }

  async function runCheck() {
    try {
      update = await check();

      if (!update) {
        return;
      }

      currentVersion.value = update.currentVersion;
      newVersion.value = update.version;
      status.value = "available";
    } catch (error) {
      // The startup check is silent: a failed check (e.g. offline, or no
      // release published yet) must never interrupt the user.
      console.warn("Update check failed:", error);
      status.value = "idle";
    }
  }

  async function startDownload() {
    if (!update) {
      return;
    }

    status.value = "downloading";
    errorMessage.value = "";
    downloadedBytes.value = 0;
    totalBytes.value = 0;

    try {
      await update.download(onDownloadEvent);
      status.value = "downloaded";
    } catch (error) {
      errorMessage.value = toErrorMessage(error, "Could not download the update.");
      status.value = "error";
    }
  }

  async function installNow() {
    if (!update) {
      return;
    }

    status.value = "installing";

    try {
      await update.install();
      // On Windows the installer exits the app itself; on macOS/Linux this
      // restarts into the new version.
      await relaunch();
    } catch (error) {
      errorMessage.value = toErrorMessage(error, "Could not install the update.");
      status.value = "error";
    }
  }

  function dismiss() {
    update?.close().catch(() => {});
    update = null;
    status.value = "idle";
    errorMessage.value = "";
  }

  const isVisible = computed(() => status.value !== "idle");
  const progressPercent = computed(() => {
    if (totalBytes.value <= 0) {
      return 0;
    }
    return Math.min(100, Math.round((downloadedBytes.value / totalBytes.value) * 100));
  });

  return {
    status,
    errorMessage,
    currentVersion,
    newVersion,
    progressPercent,
    isVisible,
    initialize,
    startDownload,
    installNow,
    dismiss,
  };
}
