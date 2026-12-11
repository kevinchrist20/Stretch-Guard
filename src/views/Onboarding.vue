<script setup>
import {
  PersonStanding,
  Eye,
  Sparkles,
  ShieldCheck,
  ChevronRight,
} from "@lucide/vue";

const emit = defineEmits(["choose"]);

const options = [
  {
    value: "movement",
    label: "move more",
    desc: "posture, circulation, and stretch prompts",
    icon: PersonStanding,
  },
  {
    value: "eyes",
    label: "rest my eyes",
    desc: "20-20-20 eye breaks and eye-rest prompts",
    icon: Eye,
  },
  {
    value: "both",
    label: "both",
    desc: "movement plus eye breaks",
    icon: Sparkles,
  },
];
</script>

<template>
  <div class="onboarding">
    <header class="titlebar">
      <div class="logo">
        <img src="../assets/icon.svg" alt="Stretch Guard" width="24" />
        <h1>stretch_guard</h1>
      </div>
      <span class="step">// first run</span>
    </header>

    <main>
      <h2>what do you want to protect?</h2>
      <p class="intro">
        This picks your break prompts and eye-break cadence. You can change it
        later in settings.
      </p>

      <div class="choices">
        <button
          v-for="option in options"
          :key="option.value"
          type="button"
          class="choice"
          @click="emit('choose', option.value)"
        >
          <span class="choice-icon">
            <component :is="option.icon" :size="20" />
          </span>
          <span class="choice-copy">
            <strong>{{ option.label }}</strong>
            <span>{{ option.desc }}</span>
          </span>
          <ChevronRight :size="16" class="chev" />
        </button>
      </div>
    </main>

    <footer class="privacy">
      <ShieldCheck :size="16" />
      <p>
        camera pose detection is optional and never runs in the background. eye
        breaks never use it. no account, no tracking — everything stays on this
        Mac.
      </p>
    </footer>
  </div>
</template>

<style scoped>
.onboarding {
  display: flex;
  flex-direction: column;
  height: 100vh;
  overflow-y: auto;
  padding: 22px 22px 18px;
  max-width: 440px;
  margin: 0 auto;
}

.titlebar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 28px;
}

.logo {
  display: flex;
  align-items: center;
  gap: 10px;
}

h1 {
  font-size: 16px;
  font-weight: 700;
  color: var(--text);
  letter-spacing: 0.5px;
}

.step {
  font-size: 11px;
  color: var(--muted);
}

main {
  flex: 1;
}

h2 {
  font-size: 22px;
  line-height: 1.25;
  font-weight: 700;
  letter-spacing: 0.3px;
  color: var(--text);
  margin-bottom: 10px;
}

.intro {
  font-size: 12px;
  line-height: 1.6;
  color: var(--muted);
  margin-bottom: 20px;
}

.choices {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.choice {
  display: flex;
  align-items: center;
  gap: 12px;
  width: 100%;
  padding: 13px 14px;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 10px;
  color: var(--text);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color 0.2s, background 0.2s, transform 0.2s;
}

.choice:hover {
  border-color: var(--accent);
  background: var(--card);
  transform: translateY(-1px);
}

.choice-icon {
  flex-shrink: 0;
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  border-radius: 9px;
  background: var(--accent-soft);
  color: var(--accent);
}

.choice-copy {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.choice-copy strong {
  font-size: 13px;
  font-weight: 700;
  text-transform: lowercase;
}

.choice-copy span {
  font-size: 11px;
  color: var(--muted);
}

.chev {
  flex-shrink: 0;
  color: var(--muted);
  transition: color 0.2s;
}

.choice:hover .chev {
  color: var(--accent);
}

.privacy {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding-top: 14px;
  margin-top: 20px;
  border-top: 1px solid var(--border);
  color: var(--muted);
}

.privacy svg {
  flex-shrink: 0;
  margin-top: 1px;
  color: var(--accent);
}

.privacy p {
  font-size: 10px;
  line-height: 1.55;
}
</style>
