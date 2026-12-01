<script setup lang="ts">
import { ref } from 'vue';
import ServerPanel from './components/ServerPanel.vue';
import LogsPanel from './components/LogsPanel.vue';
import ConfigPanel from './components/ConfigPanel.vue';
import DatabasePanel from './components/DatabasePanel.vue';

const tabs = [
  { id: 'server', label: 'Сервер' },
  { id: 'logs', label: 'Логи' },
  { id: 'config', label: 'Конфиг' },
  { id: 'db', label: 'База данных' },
] as const;
const active = ref<(typeof tabs)[number]['id']>('server');
</script>

<template>
  <div class="shell">
    <nav>
      <h1>RP Server Manager</h1>
      <button
        v-for="t in tabs"
        :key="t.id"
        :class="{ active: active === t.id }"
        @click="active = t.id"
      >
        {{ t.label }}
      </button>
    </nav>
    <main>
      <ServerPanel v-show="active === 'server'" />
      <LogsPanel v-show="active === 'logs'" />
      <ConfigPanel v-show="active === 'config'" />
      <DatabasePanel v-show="active === 'db'" />
    </main>
  </div>
</template>

<style scoped>
.shell {
  display: grid;
  grid-template-columns: 200px 1fr;
  height: 100vh;
}
nav {
  background: var(--panel);
  border-right: 1px solid var(--border);
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
h1 {
  font-size: 15px;
  margin: 0 0 12px;
  color: var(--accent);
}
nav button {
  text-align: left;
  border-color: transparent;
}
nav button.active {
  border-color: var(--accent);
}
main {
  padding: 20px;
  overflow: auto;
}
</style>
