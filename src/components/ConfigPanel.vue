<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { api, type Issue } from '../api';
import { settings } from '../settings';

const text = ref('');
const issues = ref<Issue[]>([]);
const message = ref('');
const failed = ref(false);

const errorCount = computed(() => issues.value.filter((i) => i.severity === 'error').length);

let debounce: ReturnType<typeof setTimeout> | undefined;
watch(text, (value) => {
  clearTimeout(debounce);
  debounce = setTimeout(async () => {
    issues.value = await api.validateConfig(value);
  }, 250);
});

async function load() {
  try {
    text.value = await api.readConfig(settings.configPath);
    message.value = 'Загружено';
    failed.value = false;
  } catch (e) {
    message.value = String(e);
    failed.value = true;
  }
}

async function save() {
  try {
    await api.saveConfig(settings.configPath, text.value);
    message.value = 'Сохранено';
    failed.value = false;
  } catch (e) {
    message.value = String(e);
    failed.value = true;
  }
}
</script>

<template>
  <section>
    <label>Путь к server.cfg</label>
    <div class="row">
      <input v-model="settings.configPath" class="grow" />
      <button @click="load">Открыть</button>
      <button class="primary" :disabled="errorCount > 0" @click="save">Сохранить</button>
    </div>
    <p :class="failed ? 'msg-err' : 'msg-ok'">{{ message }}</p>
    <div class="editor">
      <textarea v-model="text" spellcheck="false" />
      <ul class="issues">
        <li v-if="issues.length === 0">Ошибок нет</li>
        <li v-for="(i, n) in issues" :key="n" :class="i.severity">
          {{ i.line ? `строка ${i.line}` : 'файл' }}: {{ i.message }}
        </li>
      </ul>
    </div>
  </section>
</template>

<style scoped>
.editor {
  display: grid;
  grid-template-columns: 1fr 300px;
  gap: 12px;
  height: calc(100vh - 170px);
}
textarea {
  height: 100%;
  resize: none;
  font:
    13px/1.5 Consolas,
    monospace;
}
.issues {
  list-style: none;
  margin: 0;
  padding: 10px;
  overflow: auto;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 8px;
  font-size: 13px;
}
.issues li {
  margin-bottom: 8px;
}
.error {
  color: var(--err);
}
.warning {
  color: var(--warn);
}
</style>
