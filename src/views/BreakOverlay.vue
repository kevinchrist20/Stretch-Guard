<script setup>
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
  ScanEye,
  Check,
  Armchair,
  SkipForward,
} from "@lucide/vue";
import { usePoseDetection } from "../composables/usePoseDetection";

const props = defineProps({
  timeRemaining: { type: Number, required: true },
  cameraEnabled: { type: Boolean, default: false },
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
</script>

<template>
  <div class="overlay">
    <div class="break-card">
      <div class="glow"></div>
      <h1>time to stretch<span class="cursor">_</span></h1>
      <CountdownTimer :seconds="timeRemaining" label="break ends in" large />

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
        <ScanEye v-else-if="poseStatus === 'unknown'" :size="15" />
        <Check v-else-if="poseStatus === 'standing' || poseStatus === 'moving'" :size="15" />
        <Armchair v-else :size="15" />

        <template v-if="poseStatus === 'loading'">
          starting camera…
        </template>
        <template v-else-if="poseStatus === 'unavailable'">
          camera unavailable
        </template>
        <template v-else-if="poseStatus === 'unknown'">
          no one detected — step into frame
        </template>
        <template v-else-if="poseStatus === 'standing'">
          great — you're standing!
        </template>
        <template v-else-if="poseStatus === 'moving'">
          nice — keep moving!
        </template>
        <template v-else>
          still sitting — try to stand up and stretch
        </template>
      </div>

      <button class="dismiss-btn" @click="emit('dismiss')">
        <SkipForward :size="14" />
        skip this break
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
  padding: 48px 40px;
  max-width: 440px;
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

h1 {
  font-size: 26px;
  font-weight: 700;
  letter-spacing: 0.5px;
  margin-bottom: 24px;
  color: var(--text);
}

.cursor {
  color: var(--accent);
  animation: blink 1.1s steps(1) infinite;
}

@keyframes blink {
  50% { opacity: 0; }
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
  width: 180px;
  height: 135px;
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
