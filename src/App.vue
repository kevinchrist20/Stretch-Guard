<script setup>
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import Settings from "./views/Settings.vue";
import BreakOverlay from "./views/BreakOverlay.vue";
import { useTauriEvent } from "./composables/useTauriEvent";

const currentView = ref("settings"); // 'settings' | 'break'
const breakTimeRemaining = ref(0);
const stretchSuggestion = ref("");
const poseStatus = ref("");

// Break lifecycle events from the Rust backend.
useTauriEvent("break-started", (event) => {
  currentView.value = "break";
  breakTimeRemaining.value = event.payload.duration_secs;
  stretchSuggestion.value = event.payload.suggestion;
});

useTauriEvent("break-ended", () => {
  currentView.value = "settings";
});

useTauriEvent("break-tick", (event) => {
  breakTimeRemaining.value = event.payload.remaining_secs;
});

useTauriEvent("pose-update", (event) => {
  poseStatus.value = event.payload.status;
});

function dismissBreak() {
  invoke("dismiss_break");
  currentView.value = "settings";
}
</script>

<template>
  <Settings v-if="currentView === 'settings'" />
  <BreakOverlay
    v-else
    :time-remaining="breakTimeRemaining"
    :suggestion="stretchSuggestion"
    :pose-status="poseStatus"
    @dismiss="dismissBreak"
  />
</template>
