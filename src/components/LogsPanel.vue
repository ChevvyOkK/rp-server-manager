<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { api, type LogLine } from '../api';

const lines = ref<LogLine[]>([]);
const filter = ref('');
const follow = ref(true);
const box = ref<HTMLElement>();
let lastId = 0;
let timer: ReturnType<typeof setInterval> | undefined;

async function poll() {
  try {
    const fresh = await api.logs(filter.value, lastId);
    if (fresh.length === 0) return;
    lastId = fresh[fresh.length - 1].id;
    lines.value = [...lines.value, ...fresh].slice(-5000);
    if (follow.value) {
      await nextTick();
      if (box.value) box.value.scrollTop = box.value.scrollHeight;
    }
  } catch {
    // Backend not ready yet; the next tick retries.
  }
}

async function reload() {
  lines.value = [];
  lastId = 0;
  await poll();
}

async function clear() {
  await api.clearLogs();
  await reload();
}

watch(filter, reload);
onMounted(() => {
  void poll();
  timer = setInterval(poll, 800);
});
onUnmounted(() => clearInterval(timer));
</script>

<template>
  <section>
    <div class="row">
      <input v-model="filter" class="grow" placeholder="Фильтр (например: error, chat)" />
      <label class="inline"><input v-model="follow" type="checkbox" /> Автопрокрутка</label>
      <button @click="clear">Очистить</button>
    </div>
    <div ref="box" class="log">
      <div v-for="l in lines" :key="l.id" :class="l.level">{{ l.text }}</div>
      <div v-if="lines.length === 0" class="empty">Нет строк</div>
    </div>
  </section>
</template>

<style scoped>
section {
  display: grid;
  gap: 12px;
  grid-template-rows: auto 1fr;
  height: calc(100vh - 40px);
}
.inline {
  display: flex;
  gap: 6px;
  align-items: center;
  margin: 0;
  white-space: nowrap;
}
.inline input {
  width: auto;
}
.log {
  background: #010409;
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 10px;
  overflow: auto;
  font:
    12px/1.5 Consolas,
    monospace;
  white-space: pre-wrap;
}
.error {
  color: var(--err);
}
.warn {
  color: var(--warn);
}
.empty {
  color: var(--muted);
}
</style>
