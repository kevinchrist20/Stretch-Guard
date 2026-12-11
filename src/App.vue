<script setup>
import { getCurrentWindow } from "@tauri-apps/api/window";
import Settings from "./views/Settings.vue";
import BreakWindow from "./views/BreakWindow.vue";
import EyeBreakWindow from "./views/EyeBreakWindow.vue";

// Same bundle runs in three windows: "main" is the settings UI that
// lives in the tray, "break" is the fullscreen overlay, and "eye" is the
// ambient 20-20-20 card shown in the top-right corner.
const label = getCurrentWindow().label;
const isBreakWindow = label === "break";
const isEyeWindow = label === "eye";
</script>

<template>
  <EyeBreakWindow v-if="isEyeWindow" />
  <BreakWindow v-else-if="isBreakWindow" />
  <Settings v-else />
</template>
