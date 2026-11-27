<script setup>
import { ref, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Settings from "./views/Settings.vue";
import BreakOverlay from "./views/BreakOverlay.vue";

const currentView = ref("settings"); // 'settings' | 'break'
const breakTimeRemaining = ref(0);
const stretchSuggestion = ref("");
const poseStatus = ref("");

onMounted(async () => {
  // Listen for break events from the Rust backend
  await listen("break-started", (event) => {
    currentView.value = "break";
    breakTimeRemaining.value = event.payload.duration_secs;
    stretchSuggestion.value = event.payload.suggestion;
  });

  await listen("break-ended", () => {
    currentView.value = "settings";
  });

  await listen("break-tick", (event) => {
    breakTimeRemaining.value = event.payload.remaining_secs;
  });

  await listen("pose-update", (event) => {
    poseStatus.value = event.payload.status;
  });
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
