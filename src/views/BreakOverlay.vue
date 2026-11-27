<script setup>
import CountdownTimer from "../components/CountdownTimer.vue";
import { usePoseDetection } from "../composables/usePoseDetection";

const props = defineProps({
  timeRemaining: { type: Number, required: true },
  cameraEnabled: { type: Boolean, default: false },
});

const emit = defineEmits(["dismiss"]);

const { poseStatus, cameraOn, videoRef } = usePoseDetection(props.cameraEnabled);

const stretches = [
  { emoji: "🙆", name: "Neck rolls", desc: "Slowly roll your head in circles, 5 each direction" },
  { emoji: "🤸", name: "Standing stretch", desc: "Reach for the ceiling, then touch your toes" },
  { emoji: "🚶", name: "Walk around", desc: "Take a short walk — refill your water" },
  { emoji: "👀", name: "Eye rest", desc: "Look at something 20ft away for 20 seconds" },
  { emoji: "💪", name: "Shoulder shrugs", desc: "Raise shoulders to ears, hold 5s, release. Repeat 10x" },
  { emoji: "🧘", name: "Seated twist", desc: "Sit tall, twist torso left then right, hold each 15s" },
];

const currentStretch = stretches[Math.floor(Math.random() * stretches.length)];
</script>

<template>
  <div class="overlay">
    <div class="break-card">
      <div class="glow"></div>
      <h1>Time to stretch! 🌿</h1>
      <CountdownTimer :seconds="timeRemaining" label="Break ends in" large />

      <div class="suggestion">
        <span class="emoji">{{ currentStretch.emoji }}</span>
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
        <template v-if="poseStatus === 'loading'">
          📷 Starting camera…
        </template>
        <template v-else-if="poseStatus === 'unavailable'">
          📷 Camera unavailable
        </template>
        <template v-else-if="poseStatus === 'unknown'">
          🤷 No one detected — step into frame
        </template>
        <template v-else-if="poseStatus === 'standing'">
          ✅ Great — you're standing!
        </template>
        <template v-else-if="poseStatus === 'moving'">
          🏃 Nice — keep moving!
        </template>
        <template v-else>
          🪑 Still sitting — try to stand up and stretch
        </template>
      </div>

      <button class="dismiss-btn" @click="emit('dismiss')">
        Skip this break
      </button>
    </div>
  </div>
</template>

<style scoped>
.overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.92);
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
  width: 300px;
  height: 300px;
  background: radial-gradient(circle, #4ade8020 0%, transparent 70%);
  pointer-events: none;
}

h1 {
  font-size: 28px;
  margin-bottom: 24px;
  color: #4ade80;
}

.suggestion {
  display: flex;
  align-items: center;
  gap: 16px;
  background: #1a1a24;
  border: 1px solid #2a2a3a;
  border-radius: 12px;
  padding: 20px;
  margin: 24px 0;
  text-align: left;
}

.emoji {
  font-size: 36px;
}

.suggestion strong {
  display: block;
  color: #e0e0e0;
  margin-bottom: 4px;
}

.suggestion p {
  color: #808090;
  font-size: 13px;
  line-height: 1.4;
}

.pose-video {
  width: 180px;
  height: 135px;
  object-fit: cover;
  border-radius: 12px;
  border: 1px solid #2a2a3a;
  transform: scaleX(-1); /* mirror, like a mirror should be */
  margin-bottom: 16px;
}

.pose-feedback {
  padding: 12px 20px;
  border-radius: 10px;
  font-size: 14px;
  margin-bottom: 20px;
}

.pose-feedback.loading,
.pose-feedback.unavailable,
.pose-feedback.unknown,
.pose-feedback.sitting {
  background: #f59e0b15;
  color: #f59e0b;
}

.pose-feedback.standing,
.pose-feedback.moving {
  background: #4ade8015;
  color: #4ade80;
}

.dismiss-btn {
  background: none;
  border: 1px solid #3a3a4a;
  color: #606070;
  padding: 10px 24px;
  border-radius: 8px;
  cursor: pointer;
  font-size: 13px;
  transition: all 0.2s;
}

.dismiss-btn:hover {
  border-color: #606070;
  color: #a0a0b0;
}
</style>
