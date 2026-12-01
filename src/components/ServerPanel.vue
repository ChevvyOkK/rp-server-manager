<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { api, type Status } from '../api';
import { settings } from '../settings';

const status = ref<Status>({ running: false, pid: null, stats: null });
const error = ref('');
let timer: ReturnType<typeof setInterval> | undefined;

async function refresh() {
  try {
    status.value = await api.status();
  } catch (e) {
    error.value = String(e);
  }
}

async function start() {
  error.value = '';
  try {
    await api.startServer(settings.exe, settings.cwd, settings.args);
  } catch (e) {
    error.value = String(e);
  }
  await refresh();
}

async function stop() {
  error.value = '';
  try {
    await api.stopServer();
  } catch (e) {
    error.value = String(e);
  }
  await refresh();
}

onMounted(() => {
  void refresh();
  timer = setInterval(refresh, 1000);
});
onUnmounted(() => clearInterval(timer));
</script>

<template>
  <section>
    <div class="card">
      <div class="row">
        <strong :class="status.running ? 'msg-ok' : ''">
          {{ status.running ? `Запущен (PID ${status.pid})` : 'Остановлен' }}
        </strong>
        <span class="grow" />
        <button class="primary" :disabled="status.running" @click="start">Запустить</button>
        <button class="danger" :disabled="!status.running" @click="stop">Остановить</button>
      </div>
      <p v-if="error" class="msg-err">{{ error }}</p>
      <div v-if="status.stats" class="row stats">
        <div>
          CPU: <b>{{ status.stats.cpu_percent.toFixed(1) }}%</b>
        </div>
        <div>
          RAM: <b>{{ status.stats.memory_human }}</b>
        </div>
      </div>
    </div>
    <div class="card">
      <label>Исполняемый файл сервера (FXServer.exe / ragemp-server.exe)</label>
      <input v-model="settings.exe" />
      <label>Рабочая папка</label>
      <input v-model="settings.cwd" />
      <label>Аргументы запуска</label>
      <input v-model="settings.args" />
    </div>
  </section>
</template>

<style scoped>
section {
  display: grid;
  gap: 16px;
  max-width: 760px;
}
.stats {
  margin-top: 14px;
  gap: 32px;
}
</style>
