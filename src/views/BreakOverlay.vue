<script setup>
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import CountdownTimer from "../components/CountdownTimer.vue";
import {
  RotateCw,
  PersonStanding,
  Footprints,
  Eye,
  Dumbbell,
  Rotate3d,
  LoaderCircle,
  CameraOff,
  ShieldAlert,
  ScanEye,
  Check,
  Armchair,
  SkipForward,
  Lock,
  LockOpen,
} from "@lucide/vue";
import { usePoseDetection } from "../composables/usePoseDetection";
import { useTauriEvent } from "../composables/useTauriEvent";

const props = defineProps({
  timeRemaining: { type: Number, required: true },
  cameraEnabled: { type: Boolean, default: false },
  breakGeneration: { type: Number, default: 0 },
});

const emit = defineEmits(["dismiss"]);

const { poseStatus, cameraOn, videoRef } = usePoseDetection(props.cameraEnabled);

const stretches = [
  { icon: RotateCw, name: "neck rolls", desc: "Slowly roll your head in circles, 5 each direction" },
  { icon: PersonStanding, name: "standing stretch", desc: "Reach for the ceiling, then touch your toes" },
  { icon: Footprints, name: "walk around", desc: "Take a short walk — refill your water" },
  { icon: Eye, name: "eye rest", desc: "Look at something 20ft away for 20 seconds" },
  { icon: Dumbbell, name: "shoulder shrugs", desc: "Raise shoulders to ears, hold 5s, release. Repeat 10x" },
  { icon: Rotate3d, name: "seated twist", desc: "Sit tall, twist torso left then right, hold each 15s" },
];

const currentStretch = stretches[Math.floor(Math.random() * stretches.length)];

const poseOk = computed(
  () => poseStatus.value === "standing" || poseStatus.value === "moving"
);

// Camera-enabled breaks keep input unlocked until the camera has either
// started or definitively failed. The backend only arms the guard on
// this signal, so a macOS permission prompt can never appear while the
// app is already swallowing clicks and keys.
const guardGranted = ref(true);
const guardArmed = ref(!props.cameraEnabled);
const cameraSettled = computed(
  () =>
    !props.cameraEnabled ||
    cameraOn.value ||
    poseStatus.value === "denied" ||
    poseStatus.value === "unavailable"
);
const guardPending = computed(() => props.cameraEnabled && !guardArmed.value);
// While the guard is actually swallowing clicks, the skip button is a
// lie. Show the Esc hint instead; the button only appears when clicks
// can reach it.
const guardLocked = computed(
  () => guardArmed.value && guardGranted.value && !guardPending.value
);

useTauriEvent("input-guard-status", (event) => {
  guardGranted.value = event.payload.granted;
});

async function armGuardIfSettled() {
  if (guardArmed.value || !cameraSettled.value) return;
  try {
    await invoke("arm_break_guard", { generation: props.breakGeneration });
    guardArmed.value = true;
  } catch (e) {
    console.error("Failed to arm input guard:", e);
  }
}

watch([cameraOn, poseStatus], armGuardIfSettled, { immediate: true });

// The camera is an accelerant, not a gate: standing or moving finishes
// the break early. The timer still ends it at zero either way, so a
// camera that can't see you can never keep you locked.
const finishing = ref(false);
let finishTimer = null;

watch(poseOk, (ok) => {
  if (!props.cameraEnabled) return;
  if (!ok) {
    if (finishTimer) {
      clearTimeout(finishTimer);
      finishTimer = null;
    }
    finishing.value = false;
    return;
  }
  if (finishTimer) return;
  finishing.value = true;
  finishTimer = setTimeout(() => {
    finishTimer = null;
    invoke("complete_break").catch((e) =>
      console.error("Failed to finish break early:", e)
    );
  }, 1200);
});

onMounted(async () => {
  try {
    guardGranted.value = (await invoke("get_input_guard_status")).granted;
  } catch {
    guardGranted.value = true;
  }
  window.addEventListener("keydown", onKeyDown);
});

onUnmounted(() => {
  if (finishTimer) clearTimeout(finishTimer);
  window.removeEventListener("keydown", onKeyDown);
});

// Emergency exit: works even while input is blocked, because the
// backend's event tap passes Escape through to this window.
function onKeyDown(e) {
  if (e.key === "Escape") emit("dismiss");
}

function onGuardBadgeClick() {
  if (!guardPending.value && !guardGranted.value) openPermissionSettings();
}

function openPermissionSettings() {
  invoke("open_accessibility_settings");
}
</script>

<template>
  <div class="overlay">
    <div class="break-card">
      <div class="glow"></div>

      <div
        class="guard-badge"
        :class="guardPending ? 'pending' : guardGranted ? 'locked' : 'open'"
        @click="onGuardBadgeClick"
      >
        <LoaderCircle v-if="guardPending" :size="12" class="spin" />
        <Lock v-else-if="guardGranted" :size="12" />
        <LockOpen v-else :size="12" />
        <span v-if="guardPending">camera starting — input stays free</span>
        <span v-else-if="guardGranted">input locked — esc to skip</span>
        <span v-else>unenforced — grant accessibility</span>
      </div>

      <h1>time to stretch<span class="cursor">_</span></h1>
      <CountdownTimer :seconds="timeRemaining" label="break ends in" large />

      <div v-if="finishing" class="finish-banner">
        <Check :size="15" />
        nice — you're up! finishing the break…
      </div>

      <div class="suggestion">
        <span class="stretch-icon">
          <component :is="currentStretch.icon" :size="22" />
        </span>
        <div>
          <strong>{{ currentStretch.name }}</strong>
          <p>{{ currentStretch.desc }}</p>
        </div>
      </div>

      <video
        v-show="cameraOn"
        ref="videoRef"
        class="pose-video"
        autoplay
        playsinline
        muted
      ></video>

      <div v-if="poseStatus" class="pose-feedback" :class="poseStatus">
        <LoaderCircle v-if="poseStatus === 'loading'" :size="15" class="spin" />
        <CameraOff v-else-if="poseStatus === 'unavailable'" :size="15" />
        <ShieldAlert v-else-if="poseStatus === 'denied'" :size="15" />
        <ScanEye v-else-if="poseStatus === 'unknown'" :size="15" />
        <Check v-else-if="poseOk" :size="15" />
        <Armchair v-else :size="15" />

        <template v-if="poseStatus === 'loading'">
          starting camera…
        </template>
        <template v-else-if="poseStatus === 'unavailable'">
          camera unavailable — the break still ends on time
        </template>
        <template v-else-if="poseStatus === 'denied'">
          camera blocked — the break still ends on time
        </template>
        <template v-else-if="poseStatus === 'unknown'">
          no one detected — step into frame to finish early
        </template>
        <template v-else-if="poseStatus === 'standing'">
          great — you're standing!
        </template>
        <template v-else-if="poseStatus === 'moving'">
          nice — you're moving!
        </template>
        <template v-else>
          still sitting — stand or move to finish early
        </template>
      </div>

      <div v-if="guardLocked" class="dismiss-hint">
        press <kbd>esc</kbd> to skip
      </div>
      <button v-else class="dismiss-btn" @click="emit('dismiss')">
        <SkipForward :size="14" />
        skip break (esc)
      </button>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(10, 10, 15, 0.92);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 9999;
  backdrop-filter: blur(8px);
}

.break-card {
  position: relative;
  text-align: center;
  padding: 36px 40px;
  max-width: 460px;
  width: 100%;
}

.glow {
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: 320px;
  height: 320px;
  background: radial-gradient(circle, rgba(122, 162, 247, 0.12) 0%, transparent 70%);
  pointer-events: none;
}

.guard-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  padding: 4px 10px;
  border-radius: 6px;
  margin-bottom: 16px;
}

.guard-badge.locked {
  background: rgba(125, 207, 255, 0.1);
  color: var(--cyan);
}

.guard-badge.pending {
  background: rgba(122, 162, 247, 0.1);
  color: var(--accent);
}

.guard-badge.open {
  background: rgba(224, 175, 104, 0.12);
  color: var(--amber);
  cursor: pointer;
}

h1 {
  font-size: 26px;
  font-weight: 700;
  letter-spacing: 0.5px;
  margin-bottom: 20px;
  color: var(--text);
}

.cursor {
  color: var(--accent);
  animation: blink 1.1s steps(1) infinite;
}

@keyframes blink {
  50% { opacity: 0; }
}

.finish-banner {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin-top: 16px;
  padding: 8px 14px;
  border-radius: 8px;
  background: rgba(125, 207, 255, 0.1);
  color: var(--cyan);
  font-size: 13px;
}

.suggestion {
  display: flex;
  align-items: center;
  gap: 16px;
  background: var(--card);
  border: 1px solid var(--border);
  border-radius: 10px;
  padding: 18px 20px;
  margin: 24px 0;
  text-align: left;
}

.stretch-icon {
  flex-shrink: 0;
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  border-radius: 10px;
  background: var(--accent-soft);
  color: var(--accent);
}

.suggestion strong {
  display: block;
  color: var(--text);
  margin-bottom: 4px;
  text-transform: lowercase;
}

.suggestion p {
  color: var(--muted);
  font-size: 12px;
  line-height: 1.5;
}

.pose-video {
  width: 240px;
  height: 180px;
  object-fit: cover;
  border-radius: 10px;
  border: 1px solid var(--border);
  transform: scaleX(-1); /* mirror, like a mirror should be */
  margin-bottom: 16px;
}

.pose-feedback {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 10px 18px;
  border-radius: 8px;
  font-size: 13px;
  margin-bottom: 20px;
}

.pose-feedback.loading,
.pose-feedback.unavailable,
.pose-feedback.denied,
.pose-feedback.unknown,
.pose-feedback.sitting {
  background: rgba(224, 175, 104, 0.1);
  color: var(--amber);
}

.pose-feedback.standing,
.pose-feedback.moving {
  background: rgba(125, 207, 255, 0.1);
  color: var(--cyan);
}

.spin {
  animation: spin 1.5s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

.dismiss-hint {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--muted);
}

.dismiss-hint kbd {
  font-family: var(--mono);
  font-size: 11px;
  color: var(--text);
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 2px 6px;
}

.dismiss-btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  background: none;
  border: 1px solid var(--border);
  color: var(--muted);
  padding: 10px 24px;
  border-radius: 8px;
  cursor: pointer;
  font-family: var(--mono);
  font-size: 13px;
  transition: all 0.2s;
}

.dismiss-btn:hover {
  border-color: var(--muted);
  color: var(--text);
}
</style>
