<script setup>
import { getCurrentWindow } from "@tauri-apps/api/window";
import Settings from "./views/Settings.vue";
import BreakWindow from "./views/BreakWindow.vue";

// Same bundle runs in both windows: "main" is the settings UI that
// lives in the tray, "break" is the dedicated fullscreen overlay the
// backend shows when a break starts.
const isBreakWindow = getCurrentWindow().label === "break";
</script>

<template>
  <BreakWindow v-if="isBreakWindow" />
  <Settings v-else />
</template>
