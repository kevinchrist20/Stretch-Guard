<script setup>
import { ref, onMounted, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import CountdownTimer from "../components/CountdownTimer.vue";
import { useTauriEvent } from "../composables/useTauriEvent";

const intervalMinutes = ref(60);
const breakMinutes = ref(10);
const cameraEnabled = ref(false);
const isRunning = ref(false);
const nextBreakIn = ref(0);
const meetingDetected = ref(false);

onMounted(async () => {
  try {
    const [settings, status] = await Promise.all([
      invoke("get_settings"),
      invoke("get_status"),
    ]);
    intervalMinutes.value = settings.interval_minutes;
    breakMinutes.value = settings.break_minutes;
    cameraEnabled.value = settings.camera_enabled;
    isRunning.value = status.is_running;
  } catch (e) {
    console.error("Failed to load state:", e);
  }
});

// isRunning is owned by the backend: the `timer-state-changed` event
// fires on start/stop from anywhere (UI, tray menu), so the UI never
// tracks its own optimistic copy.
useTauriEvent("timer-state-changed", (event) => {
  isRunning.value = event.payload.is_running;
});

useTauriEvent("timer-tick", (event) => {
  nextBreakIn.value = event.payload.next_break_secs;
});

useTauriEvent("meeting-status", (event) => {
  meetingDetected.value = event.payload.in_meeting;
});

async function saveSettings() {
  await invoke("update_settings", {
    settings: {
      interval_minutes: intervalMinutes.value,
      break_minutes: breakMinutes.value,
      camera_enabled: cameraEnabled.value,
    },
  });
}

async function toggleTimer() {
  if (isRunning.value) {
    await invoke("stop_timer");
  } else {
    await saveSettings();
    await invoke("start_timer");
  }
  // No local flip — the state-changed event updates isRunning.
}

function triggerBreakNow() {
  invoke("trigger_break_now");
}

watch([intervalMinutes, breakMinutes, cameraEnabled], () => {
  if (!isRunning.value) saveSettings();
});
</script>

<template>
  <div class="settings">
    <header>
      <div class="logo">
        <img src="../assets/icon.svg" alt="Stretch Guard" width="40" />
        <h1>Stretch Guard</h1>
      </div>
      <span v-if="meetingDetected" class="meeting-badge">
        📞 Meeting detected — breaks paused
      </span>
    </header>

    <div class="card">
      <h2>⏱ Timer Settings</h2>

      <label class="field">
        <span>Work interval</span>
        <div class="range-row">
          <input
            type="range"
            v-model.number="intervalMinutes"
            min="15"
            max="180"
            step="15"
            :disabled="isRunning"
          />
          <span class="value">{{ intervalMinutes }} min</span>
        </div>
      </label>

      <label class="field">
        <span>Break duration</span>
        <div class="range-row">
          <input
            type="range"
            v-model.number="breakMinutes"
            min="5"
            max="30"
            step="5"
            :disabled="isRunning"
          />
          <span class="value">{{ breakMinutes }} min</span>
        </div>
      </label>

      <label class="field toggle-field">
        <span>📷 Camera pose detection</span>
        <input type="checkbox" v-model="cameraEnabled" :disabled="isRunning" />
      </label>
    </div>

    <div class="card" v-if="isRunning">
      <h2>🟢 Active</h2>
      <CountdownTimer :seconds="nextBreakIn" label="Next break in" />
      <button class="btn btn-secondary" @click="triggerBreakNow">
        Take a break now
      </button>
    </div>

    <div class="actions">
      <button class="btn btn-primary" @click="toggleTimer">
        {{ isRunning ? "⏹ Stop" : "▶ Start" }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.settings {
  padding: 24px;
  max-width: 420px;
  margin: 0 auto;
}

header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 24px;
}

.logo {
  display: flex;
  align-items: center;
  gap: 12px;
}

h1 {
  font-size: 20px;
  font-weight: 600;
  color: #4ade80;
}

.meeting-badge {
  font-size: 12px;
  background: #f59e0b22;
  color: #f59e0b;
  padding: 4px 10px;
  border-radius: 12px;
  white-space: nowrap;
}

.card {
  background: #1a1a24;
  border: 1px solid #2a2a3a;
  border-radius: 12px;
  padding: 20px;
  margin-bottom: 16px;
}

.card h2 {
  font-size: 14px;
  font-weight: 500;
  margin-bottom: 16px;
  color: #a0a0b0;
}

.field {
  display: block;
  margin-bottom: 16px;
}

.field > span {
  display: block;
  font-size: 13px;
  color: #808090;
  margin-bottom: 6px;
}

.range-row {
  display: flex;
  align-items: center;
  gap: 12px;
}

.range-row input[type="range"] {
  flex: 1;
  accent-color: #4ade80;
}

.value {
  font-size: 14px;
  font-weight: 600;
  color: #4ade80;
  min-width: 60px;
  text-align: right;
}

.toggle-field {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.toggle-field input[type="checkbox"] {
  accent-color: #4ade80;
  width: 18px;
  height: 18px;
}

.actions {
  margin-top: 8px;
}

.btn {
  width: 100%;
  padding: 12px;
  border: none;
  border-radius: 10px;
  font-size: 15px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.2s;
}

.btn-primary {
  background: #4ade80;
  color: #0f0f14;
}

.btn-primary:hover {
  background: #22c55e;
}

.btn-secondary {
  background: #2a2a3a;
  color: #e0e0e0;
  margin-top: 12px;
}

.btn-secondary:hover {
  background: #3a3a4a;
}
</style>
