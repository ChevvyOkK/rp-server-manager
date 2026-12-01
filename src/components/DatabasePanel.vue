<script setup lang="ts">
import { ref } from 'vue';
import { api } from '../api';
import { settings } from '../settings';

const dumpFile = ref('');
const message = ref('');
const failed = ref(false);
const busy = ref(false);

async function run(action: () => Promise<string>) {
  busy.value = true;
  try {
    message.value = await action();
    failed.value = false;
  } catch (e) {
    message.value = String(e);
    failed.value = true;
  } finally {
    busy.value = false;
  }
}

const backup = () =>
  run(
    async () => `Бэкап: ${await api.backup(settings.mysqldump, settings.db, settings.backupDir)}`,
  );
const restore = () =>
  run(async () => {
    await api.restore(settings.mysql, settings.db, dumpFile.value);
    return 'База восстановлена';
  });
</script>

<template>
  <section class="card">
    <div class="grid">
      <div><label>Хост</label><input v-model="settings.db.host" /></div>
      <div><label>Порт</label><input v-model.number="settings.db.port" type="number" /></div>
      <div><label>Пользователь</label><input v-model="settings.db.user" /></div>
      <div>
        <label>Пароль (не сохраняется)</label>
        <input v-model="settings.db.password" type="password" />
      </div>
      <div><label>База</label><input v-model="settings.db.database" /></div>
      <div><label>Папка бэкапов</label><input v-model="settings.backupDir" /></div>
      <div><label>Путь к mysqldump</label><input v-model="settings.mysqldump" /></div>
      <div><label>Путь к mysql</label><input v-model="settings.mysql" /></div>
    </div>
    <div class="row actions">
      <button class="primary" :disabled="busy" @click="backup">Сделать бэкап</button>
    </div>
    <label>Файл .sql для восстановления</label>
    <div class="row">
      <input v-model="dumpFile" class="grow" placeholder="C:\FXServer\backups\rp_20260101.sql" />
      <button class="danger" :disabled="busy || !dumpFile" @click="restore">Восстановить</button>
    </div>
    <p :class="failed ? 'msg-err' : 'msg-ok'">{{ message }}</p>
  </section>
</template>

<style scoped>
section {
  max-width: 760px;
}
.grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 0 14px;
}
.actions {
  margin: 16px 0;
}
</style>
