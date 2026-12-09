<script setup>
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import BreakOverlay from "./BreakOverlay.vue";
import { useTauriEvent } from "../composables/useTauriEvent";

const breakActive = ref(false);
const timeRemaining = ref(0);
const cameraEnabled = ref(false);
const breakGeneration = ref(0);
const careFocus = ref("movement");

useTauriEvent("break-started", (event) => {
  timeRemaining.value = event.payload.duration_secs;
  cameraEnabled.value = event.payload.camera_enabled;
  breakGeneration.value = event.payload.generation;
  careFocus.value = event.payload.care_focus ?? "movement";
  breakActive.value = true;
});

useTauriEvent("break-tick", (event) => {
  timeRemaining.value = event.payload.remaining_secs;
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
    :break-generation="breakGeneration"
    :care-focus="careFocus"
    @dismiss="dismissBreak"
  />
</template>
