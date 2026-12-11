<script setup>
import { ref, onMounted, onUnmounted, watch, nextTick } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Timer, Play, Square, Camera, Video, Coffee, Pause, RefreshCw, Download, RotateCcw, PersonStanding, Eye, Sparkles, Focus } from "@lucide/vue";
import CountdownTimer from "../components/CountdownTimer.vue";
import Onboarding from "./Onboarding.vue";
import { useTauriEvent } from "../composables/useTauriEvent";
import { useUpdater } from "../composables/useUpdater";

const intervalMinutes = ref(60);
const breakMinutes = ref(10);
const cameraEnabled = ref(false);
const careFocus = ref("movement");
const eyeIntervalMinutes = ref(20);
const eyeMicroBreaks = ref(true);
const eyeSound = ref(false);
const onboarded = ref(true);
const loaded = ref(false);
const isRunning = ref(false);
const isPaused = ref(false);
const nextBreakIn = ref(0);
const meetingDetected = ref(false);
const updater = useUpdater();
let settingsLoaded = false;

const focusOptions = [
  { value: "movement", label: "move more", hint: "posture", icon: PersonStanding },
  { value: "eyes", label: "rest my eyes", hint: "20-20-20", icon: Eye },
  { value: "both", label: "both", hint: "move + eyes", icon: Sparkles },
];

// Camera preflight happens here, in the normal settings window, never
// inside an enforced break. `cameraState` drives the status copy.
const cameraState = ref("off"); // off | checking | ready | enabled | denied | unavailable
const previewVideo = ref(null);
const previewActive = ref(false);
let previewStream = null;
let previewTimer = null;

onMounted(async () => {
  // Silent auto-update check — never interrupts, only surfaces a banner.
  updater.initialize();

  try {
    const [settings, status] = await Promise.all([
      invoke("get_settings"),
      invoke("get_status"),
    ]);
    intervalMinutes.value = settings.interval_minutes;
    breakMinutes.value = settings.break_minutes;
    cameraEnabled.value = settings.camera_enabled;
    cameraState.value = settings.camera_enabled ? "enabled" : "off";
    careFocus.value = settings.care_focus ?? "movement";
    eyeIntervalMinutes.value = settings.eye_interval_minutes ?? 20;
    eyeMicroBreaks.value = settings.eye_micro_breaks ?? true;
    eyeSound.value = settings.eye_sound ?? false;
    onboarded.value = settings.onboarded ?? true;
    isRunning.value = status.is_running;
    isPaused.value = status.is_paused;
    settingsLoaded = true;
  } catch (e) {
    console.error("Failed to load state:", e);
  } finally {
    loaded.value = true;
  }
});

onUnmounted(stopPreview);

// isRunning/isPaused are owned by the backend: the `timer-state-changed`
// event fires on start/pause/resume/stop from anywhere (UI, tray menu),
// so the UI never tracks its own optimistic copy.
useTauriEvent("timer-state-changed", (event) => {
  isRunning.value = event.payload.is_running;
  isPaused.value = event.payload.is_paused;
});

useTauriEvent("timer-tick", (event) => {
  nextBreakIn.value = event.payload.next_break_secs;
});

useTauriEvent("meeting-status", (event) => {
  meetingDetected.value = event.payload.in_meeting;
});

// A scheduled break hides the settings window; release any camera
// preview immediately so the break overlay has the camera to itself.
useTauriEvent("break-started", stopPreview);

async function saveSettings() {
  await invoke("update_settings", {
    settings: {
      interval_minutes: intervalMinutes.value,
      break_minutes: breakMinutes.value,
      camera_enabled: cameraEnabled.value,
      care_focus: careFocus.value,
      eye_interval_minutes: eyeIntervalMinutes.value,
      eye_micro_breaks: eyeMicroBreaks.value,
      eye_sound: eyeSound.value,
      onboarded: onboarded.value,
    },
  });
}

async function toggleTimer() {
  if (isPaused.value) {
    await invoke("resume_timer");
  } else if (isRunning.value) {
    await invoke("pause_timer");
  } else {
    await saveSettings();
    await invoke("start_timer");
  }
}

async function stopTimer() {
  await invoke("stop_timer");
}

function triggerBreakNow() {
  invoke("trigger_break_now");
}

/// Requests the camera while the settings window is focused, shows a
/// brief preview as confirmation, then releases it. This is the only
/// place the macOS camera prompt is allowed to appear.
async function preflightCamera() {
  cameraState.value = "checking";
  try {
    const stream = await navigator.mediaDevices.getUserMedia({
      video: { width: 640, height: 480 },
    });
    previewStream = stream;
    previewActive.value = true;
    cameraEnabled.value = true;
    cameraState.value = "ready";

    await nextTick();
    if (previewVideo.value) {
      previewVideo.value.srcObject = stream;
      previewVideo.value.play().catch(() => {});
    }

    // Keep the preview just long enough to confirm the right camera,
    // then release it — the camera is only on during breaks.
    previewTimer = setTimeout(stopPreview, 3000);
    return true;
  } catch (e) {
    stopPreview();
    cameraEnabled.value = false;
    cameraState.value = e?.name === "NotAllowedError" ? "denied" : "unavailable";
    return false;
  }
}

function stopPreview() {
  if (previewTimer) {
    clearTimeout(previewTimer);
    previewTimer = null;
  }
  if (previewStream) {
    previewStream.getTracks().forEach((track) => track.stop());
    previewStream = null;
  }
  if (previewVideo.value) previewVideo.value.srcObject = null;
  previewActive.value = false;
}

async function toggleCamera() {
  if (isRunning.value) return;
  if (cameraEnabled.value) {
    stopPreview();
    cameraEnabled.value = false;
    cameraState.value = "off";
    return;
  }
  await preflightCamera();
}

async function testCamera() {
  if (isRunning.value) return;
  await preflightCamera();
}

function openCameraSettings() {
  invoke("open_camera_settings").catch((e) => console.error(e));
}

async function previewEyeBreak() {
  try {
    await saveSettings();
    await invoke("preview_eye_break");
  } catch (e) {
    console.error("Failed to preview eye break:", e);
  }
}

async function finishOnboarding(focus) {
  careFocus.value = focus;
  onboarded.value = true;
  try {
    await saveSettings();
  } catch (e) {
    console.error("Failed to save onboarding choice:", e);
  }
}

watch([intervalMinutes, breakMinutes, cameraEnabled], () => {
  if (settingsLoaded && !isRunning.value) saveSettings();
});

// Care focus and the eye settings only affect break content, so they
// are safe to change while a session is running.
watch([careFocus, eyeIntervalMinutes, eyeMicroBreaks, eyeSound], () => {
  if (settingsLoaded) saveSettings();
});
</script>

<template>
  <div v-if="!loaded" class="boot" />
  <Onboarding v-else-if="!onboarded" @choose="finishOnboarding" />
  <div v-else class="settings">
    <header class="titlebar">
      <div class="logo">
        <img src="../assets/icon.svg" alt="Stretch Guard" width="24" />
        <h1>stretch_guard</h1>
      </div>
      <span v-if="meetingDetected" class="meeting-badge">
        <Video :size="12" />
        meeting — paused
      </span>
    </header>

    <section class="card">
      <h2><Timer :size="14" /> timer settings</h2>

      <div class="field">
        <div class="field-head">
          <span class="field-name">interval_minutes</span>
          <span class="value">{{ intervalMinutes }}m</span>
        </div>
        <input
          type="range"
          v-model.number="intervalMinutes"
          min="15"
          max="180"
          step="15"
          :disabled="isRunning"
        />
      </div>

      <div class="field">
        <div class="field-head">
          <span class="field-name">break_minutes</span>
          <span class="value">{{ breakMinutes }}m</span>
        </div>
        <input
          type="range"
          v-model.number="breakMinutes"
          min="5"
          max="30"
          step="5"
          :disabled="isRunning"
        />
      </div>

      <button
        class="field toggle-field"
        role="switch"
        :aria-checked="cameraEnabled"
        :disabled="isRunning || cameraState === 'checking'"
        @click="toggleCamera"
      >
        <div class="toggle-text">
          <span class="field-name"><Camera :size="13" /> camera_pose_detection</span>
          <span class="field-hint">// optional — stand up to finish a break early</span>
        </div>
        <span class="switch" :class="{ on: cameraEnabled }">
          <span class="knob" />
        </span>
      </button>

      <p v-if="cameraState === 'checking'" class="camera-note">
        requesting camera access…
      </p>
      <p v-else-if="cameraState === 'denied'" class="camera-note error">
        camera blocked —
        <button class="link" @click="openCameraSettings">open system settings</button>
      </p>
      <p v-else-if="cameraState === 'unavailable'" class="camera-note error">
        no usable camera found — pose detection is off
      </p>
      <div v-else-if="previewActive" class="camera-preview">
        <video ref="previewVideo" autoplay playsinline muted />
        <span>camera ready — preview only</span>
      </div>
      <p v-else-if="cameraEnabled && !isRunning" class="camera-note">
        camera enabled ·
        <button class="link" @click="testCamera">test</button>
      </p>
    </section>

    <section class="card">
      <h2><Focus :size="14" /> care_focus</h2>

      <div class="focus-options" role="radiogroup" aria-label="Care focus">
        <button
          v-for="option in focusOptions"
          :key="option.value"
          type="button"
          role="radio"
          :aria-checked="careFocus === option.value"
          class="focus-option"
          :class="{ active: careFocus === option.value }"
          @click="careFocus = option.value"
        >
          <component :is="option.icon" :size="18" />
          <strong>{{ option.label }}</strong>
          <span>{{ option.hint }}</span>
        </button>
      </div>

      <div v-if="careFocus !== 'movement'" class="eye-interval">
        <button
          class="eye-toggle-row"
          role="switch"
          :aria-checked="eyeMicroBreaks"
          @click="eyeMicroBreaks = !eyeMicroBreaks"
        >
          <span class="field-name">20-20-20 card</span>
          <span class="switch" :class="{ on: eyeMicroBreaks }">
            <span class="knob" />
          </span>
        </button>

        <template v-if="eyeMicroBreaks">
          <div class="field-head">
            <span class="field-name">eye_break_every</span>
            <span class="value">{{ eyeIntervalMinutes }}m</span>
          </div>
          <input
            type="range"
            v-model.number="eyeIntervalMinutes"
            min="20"
            max="60"
            step="10"
          />

          <button
            class="eye-toggle-row sound-row"
            role="switch"
            :aria-checked="eyeSound"
            @click="eyeSound = !eyeSound"
          >
            <span class="field-name">soft chime</span>
            <span class="switch" :class="{ on: eyeSound }">
              <span class="knob" />
            </span>
          </button>

          <div class="eye-interval-actions">
            <span class="field-hint">// 20-second card · no camera · no lock</span>
            <button class="link" @click="previewEyeBreak">preview</button>
          </div>
        </template>

        <p v-else class="focus-note">
          // big breaks still include eye-rest prompts
        </p>
      </div>

      <p class="focus-note">
        {{ careFocus === "movement"
          ? "// sets the prompts you'll see during a break"
          : "// shapes break prompts and the eye cadence" }}
      </p>
    </section>

    <section class="card session" v-if="isRunning">
      <h2 :class="{ paused: isPaused }">
        <span class="pulse-dot" :class="{ paused: isPaused }" />
        {{ isPaused ? "session_paused" : "session_active" }}
      </h2>
      <CountdownTimer :seconds="nextBreakIn" :label="isPaused ? 'paused — resumes on continue' : 'next break in'" />
      <button class="btn btn-secondary" @click="triggerBreakNow">
        <Coffee :size="15" />
        take a break now
      </button>
    </section>

    <section class="card update" v-if="updater.isVisible.value">
      <h2><RefreshCw :size="14" /> update_available</h2>

      <template v-if="updater.status.value === 'available'">
        <p class="update-text">v{{ updater.newVersion.value }} is ready to install</p>
        <div class="update-row">
          <button class="btn btn-primary" @click="updater.startDownload">
            <Download :size="14" />
            download
          </button>
          <button class="btn btn-ghost" @click="updater.dismiss">later</button>
        </div>
      </template>

      <template v-else-if="updater.status.value === 'downloading'">
        <p class="update-text">downloading — {{ updater.progressPercent.value }}%</p>
        <div class="progress">
          <div class="progress-fill" :style="{ width: updater.progressPercent.value + '%' }" />
        </div>
      </template>

      <template v-else-if="updater.status.value === 'downloaded'">
        <p class="update-text">update downloaded — restart to apply</p>
        <div class="update-row">
          <button class="btn btn-primary" @click="updater.installNow">
            <RotateCcw :size="14" />
            restart &amp; update
          </button>
          <button class="btn btn-ghost" @click="updater.dismiss">later</button>
        </div>
      </template>

      <template v-else-if="updater.status.value === 'installing'">
        <p class="update-text">restarting into the new version…</p>
      </template>

      <template v-else-if="updater.status.value === 'error'">
        <p class="update-text update-error">{{ updater.errorMessage.value }}</p>
        <div class="update-row">
          <button class="btn btn-secondary" @click="updater.startDownload">retry</button>
          <button class="btn btn-ghost" @click="updater.dismiss">later</button>
        </div>
      </template>
    </section>

    <footer class="actions">
      <div class="actions-row" v-if="isRunning">
        <button class="btn btn-primary" @click="toggleTimer">
          <component :is="isPaused ? Play : Pause" :size="15" :stroke-width="2.5" />
          {{ isPaused ? "resume_guard" : "pause_guard" }}
        </button>
        <button class="btn btn-ghost" @click="stopTimer">
          <Square :size="13" :stroke-width="2.5" />
          stop
        </button>
      </div>
      <button class="btn btn-primary" v-else @click="toggleTimer">
        <Play :size="15" :stroke-width="2.5" />
        start_guard
      </button>
    </footer>
  </div>
</template>

<style scoped>
.boot {
  height: 100vh;
  background: var(--bg);
}

.settings {
  height: 100vh;
  overflow-y: auto;
  padding: 20px 20px 0;
  max-width: 440px;
  margin: 0 auto;
}

.settings::-webkit-scrollbar {
  width: 8px;
}

.settings::-webkit-scrollbar-thumb {
  background: var(--border);
  border-radius: 4px;
}

.settings::-webkit-scrollbar-track {
  background: transparent;
}

.titlebar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 20px;
}

.logo {
  display: flex;
  align-items: center;
  gap: 10px;
}

h1 {
  font-size: 16px;
  font-weight: 700;
  color: var(--text);
  letter-spacing: 0.5px;
}

.meeting-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  background: rgba(224, 175, 104, 0.12);
  color: var(--amber);
  padding: 4px 10px;
  border-radius: 6px;
  white-space: nowrap;
}

.card {
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: 10px;
  padding: 16px;
  margin-bottom: 14px;
}

.card h2 {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  font-weight: 600;
  margin-bottom: 16px;
  color: var(--muted);
  text-transform: lowercase;
}

.field {
  margin-bottom: 18px;
}

.field:last-child {
  margin-bottom: 0;
}

.field-head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  margin-bottom: 10px;
}

.field-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--text);
}

.field-hint {
  display: block;
  font-size: 11px;
  color: var(--muted);
  margin-top: 3px;
}

.value {
  font-size: 12px;
  font-weight: 700;
  color: var(--accent);
  font-variant-numeric: tabular-nums;
}

input[type="range"] {
  -webkit-appearance: none;
  appearance: none;
  width: 100%;
  height: 4px;
  background: var(--border);
  border-radius: 2px;
  outline: none;
  cursor: pointer;
}

input[type="range"]::-webkit-slider-thumb {
  -webkit-appearance: none;
  width: 14px;
  height: 14px;
  border-radius: 4px;
  background: var(--accent);
  border: none;
  cursor: pointer;
  box-shadow: 0 0 0 3px var(--accent-soft);
}

input[type="range"]:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}

.toggle-field {
  display: flex;
  justify-content: space-between;
  align-items: center;
  width: 100%;
  background: none;
  border: none;
  font: inherit;
  text-align: left;
  cursor: pointer;
  padding: 0;
}

.toggle-field:disabled {
  cursor: not-allowed;
}

.toggle-field:disabled .switch {
  opacity: 0.45;
}

.switch {
  flex-shrink: 0;
  width: 38px;
  height: 22px;
  border-radius: 6px;
  background: var(--border);
  padding: 3px;
  transition: background 0.2s;
}

.switch.on {
  background: var(--accent);
}

.knob {
  display: block;
  width: 16px;
  height: 16px;
  border-radius: 4px;
  background: var(--surface);
  transition: transform 0.2s;
}

.switch.on .knob {
  transform: translateX(16px);
  background: var(--bg);
}

.camera-note {
  margin: -8px 0 0;
  font-size: 11px;
  color: var(--muted);
}

.camera-note.error {
  color: var(--amber);
}

.link {
  background: none;
  border: none;
  padding: 0;
  font: inherit;
  color: var(--accent);
  cursor: pointer;
  text-decoration: underline;
}

.link:hover {
  color: var(--cyan);
}

.camera-preview {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: -8px;
  font-size: 11px;
  color: var(--muted);
}

.camera-preview video {
  width: 96px;
  height: 72px;
  object-fit: cover;
  border-radius: 8px;
  border: 1px solid var(--border);
  transform: scaleX(-1);
  background: var(--surface);
}

.focus-options {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
}

.focus-option {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 3px;
  padding: 10px 6px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 8px;
  color: var(--muted);
  font-family: var(--mono);
  cursor: pointer;
  transition: all 0.2s;
}

.focus-option:hover {
  border-color: var(--accent);
}

.focus-option strong {
  font-size: 11px;
  color: var(--text);
}

.focus-option span {
  font-size: 10px;
  color: var(--muted);
}

.focus-option.active {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent);
}

.focus-option.active strong,
.focus-option.active span {
  color: var(--accent);
}

.focus-note {
  margin: 10px 0 0;
  font-size: 11px;
  color: var(--muted);
}

.eye-interval {
  margin-top: 16px;
  padding-top: 14px;
  border-top: 1px solid var(--border);
}

.eye-toggle-row {
  display: flex;
  justify-content: space-between;
  align-items: center;
  width: 100%;
  background: none;
  border: none;
  font: inherit;
  text-align: left;
  cursor: pointer;
  padding: 0;
}

.sound-row {
  margin-top: 12px;
}

.eye-interval .field-head {
  margin-top: 12px;
  margin-bottom: 8px;
}

.eye-interval-actions {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  gap: 10px;
  margin-top: 8px;
}

.eye-interval-actions .field-hint {
  margin-top: 0;
}

.session {
  border-color: rgba(122, 162, 247, 0.4);
}

.session h2 {
  color: var(--accent);
}

.session h2.paused {
  color: var(--muted);
}

.pulse-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--cyan);
  box-shadow: 0 0 8px var(--cyan);
  animation: pulse 2s ease-in-out infinite;
}

.pulse-dot.paused {
  background: var(--muted);
  box-shadow: none;
  animation: none;
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.35; }
}

.update {
  border-color: rgba(122, 162, 247, 0.4);
}

.update h2 {
  color: var(--accent);
}

.update-text {
  font-size: 12px;
  color: var(--text);
  margin: 0 0 12px;
}

.update-error {
  color: var(--amber);
}

.update-row {
  display: flex;
  gap: 10px;
}

.update-row .btn {
  flex: 1;
  width: auto;
  padding: 10px;
  font-size: 12px;
}

.progress {
  height: 5px;
  background: var(--border);
  border-radius: 3px;
  overflow: hidden;
}

.progress-fill {
  height: 100%;
  background: var(--accent);
  box-shadow: 0 0 8px var(--accent-soft);
  transition: width 0.2s ease;
}

.actions {
  position: sticky;
  bottom: 0;
  margin: 4px -20px 0;
  padding: 10px 20px 14px;
  background: linear-gradient(to bottom, transparent, var(--bg) 45%);
}

.actions-row {
  display: flex;
  gap: 10px;
}

.btn {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  width: 100%;
  padding: 12px;
  border: none;
  border-radius: 10px;
  font-family: var(--mono);
  font-size: 14px;
  font-weight: 700;
  letter-spacing: 0.5px;
  cursor: pointer;
  transition: all 0.2s;
}

.actions-row .btn-primary {
  flex: 1;
}

.btn-ghost {
  width: auto;
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--red);
  padding: 12px 18px;
}

.btn-ghost:hover {
  border-color: var(--red);
}

.btn-primary {
  background: var(--accent);
  color: var(--bg);
  box-shadow: 0 0 20px var(--accent-soft);
}

.btn-primary:hover {
  background: var(--cyan);
}

.btn-secondary {
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--text);
  margin-top: 14px;
}

.btn-secondary:hover {
  border-color: var(--accent);
  color: var(--accent);
}
</style>
