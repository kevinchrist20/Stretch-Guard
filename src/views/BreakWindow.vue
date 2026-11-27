<script setup>
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import BreakOverlay from "./BreakOverlay.vue";
import { useTauriEvent } from "../composables/useTauriEvent";

const breakActive = ref(false);
const timeRemaining = ref(0);
const cameraEnabled = ref(false);

useTauriEvent("break-started", async (event) => {
  timeRemaining.value = event.payload.duration_secs;
  try {
    const settings = await invoke("get_settings");
    cameraEnabled.value = settings.camera_enabled;
  } catch (e) {
    console.error("Failed to load settings for break:", e);
    cameraEnabled.value = false;
  }
  breakActive.value = true;
});

// The backend hides this window when the break ends (naturally, via
// skip, or via stop); unmounting the overlay releases the camera.
useTauriEvent("break-ended", () => {
  breakActive.value = false;
});

function dismissBreak() {
  // Backend emits break-ended and hides the window.
  invoke("dismiss_break");
}
</script>

<template>
  <BreakOverlay
    v-if="breakActive"
    :time-remaining="timeRemaining"
    :camera-enabled="cameraEnabled"
    @dismiss="dismissBreak"
  />
</template>
