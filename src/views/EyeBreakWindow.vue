<script setup>
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Eye } from "@lucide/vue";
import CountdownTimer from "../components/CountdownTimer.vue";
import { useTauriEvent } from "../composables/useTauriEvent";

const active = ref(false);
const remaining = ref(20);
const prompt = ref("look at something 20 ft away");
const sound = ref(false);

let audioCtx = null;

async function playChime() {
  try {
    const AudioCtx = window.AudioContext || window.webkitAudioContext;
    if (!AudioCtx) return;

    audioCtx ??= new AudioCtx();
    if (audioCtx.state === "suspended") await audioCtx.resume();

    const now = audioCtx.currentTime;
    // A quiet two-note cue, not an alarm.
    [523.25, 659.25].forEach((freq, index) => {
      const start = now + index * 0.12;
      const osc = audioCtx.createOscillator();
      const gain = audioCtx.createGain();

      osc.type = "sine";
      osc.frequency.value = freq;
      gain.gain.setValueAtTime(0, start);
      gain.gain.linearRampToValueAtTime(0.055, start + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.9);

      osc.connect(gain).connect(audioCtx.destination);
      osc.start(start);
      osc.stop(start + 0.95);
    });
  } catch (e) {
    console.error("Failed to play eye break chime:", e);
  }
}

useTauriEvent("eye-break-started", (event) => {
  remaining.value = event.payload.duration_secs;
  prompt.value = event.payload.prompt;
  sound.value = event.payload.sound ?? false;
  active.value = true;
  if (sound.value) playChime();
});

useTauriEvent("eye-break-tick", (event) => {
  remaining.value = event.payload.remaining_secs;
  // Defensive: if the window loaded after the started event, the first
  // tick still brings the card up.
  active.value = true;
});

useTauriEvent("eye-break-ended", () => {
  active.value = false;
});

function dismiss() {
  invoke("dismiss_eye_break").catch((e) =>
    console.error("Failed to dismiss eye break:", e)
  );
}
</script>

<template>
  <div v-if="active" class="eye-card">
    <div class="eye-icon">
      <Eye :size="19" />
    </div>

    <div class="eye-copy">
      <span class="eyebrow">// 20-20-20</span>
      <strong>{{ prompt }}</strong>
      <span class="sub">for 20 seconds — no camera, no lock</span>
    </div>

    <div class="eye-right">
      <CountdownTimer :seconds="remaining" />
      <button class="later" @click="dismiss">later</button>
    </div>
  </div>
</template>

<style scoped>
:global(html),
:global(body) {
  background: var(--card);
}

.eye-card {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  height: 100vh;
  padding: 16px 16px 14px;
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: 12px;
}

.eye-icon {
  flex-shrink: 0;
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  border-radius: 10px;
  background: var(--accent-soft);
  color: var(--accent);
}

.eye-copy {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.eyebrow {
  font-size: 10px;
  letter-spacing: 0.5px;
  color: var(--accent);
}

.eye-copy strong {
  font-size: 13px;
  line-height: 1.35;
  color: var(--text);
}

.sub {
  font-size: 10px;
  color: var(--muted);
}

.eye-right {
  flex-shrink: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}

.eye-right :deep(.countdown) {
  gap: 0;
}

.eye-right :deep(.time) {
  font-size: 24px;
}

.later {
  background: none;
  border: none;
  color: var(--muted);
  font-family: var(--mono);
  font-size: 10px;
  cursor: pointer;
  padding: 2px 6px;
}

.later:hover {
  color: var(--text);
  text-decoration: underline;
}
</style>
