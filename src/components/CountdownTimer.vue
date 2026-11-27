<script setup>
import { computed } from "vue";

const props = defineProps({
  seconds: { type: Number, required: true },
  label: { type: String, default: "" },
  large: { type: Boolean, default: false },
});

const display = computed(() => {
  const h = Math.floor(props.seconds / 3600);
  const m = Math.floor((props.seconds % 3600) / 60);
  const s = props.seconds % 60;
  const pad = (n) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
});
</script>

<template>
  <div class="countdown" :class="{ large }">
    <span class="label" v-if="label">// {{ label }}</span>
    <span class="time">{{ display }}</span>
  </div>
</template>

<style scoped>
.countdown {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
}

.label {
  font-size: 11px;
  color: var(--muted);
  letter-spacing: 0.5px;
}

.time {
  font-size: 30px;
  font-weight: 700;
  color: var(--text);
  font-variant-numeric: tabular-nums;
  letter-spacing: 1px;
}

.large .time {
  font-size: 56px;
  color: var(--accent);
  text-shadow: 0 0 24px var(--accent-soft);
}
</style>
