import { reactive, watch } from 'vue';

const KEY = 'rp-server-manager.settings';

const defaults = {
  exe: 'C:\\FXServer\\FXServer.exe',
  cwd: 'C:\\FXServer',
  args: '+exec server.cfg',
  configPath: 'C:\\FXServer\\server.cfg',
  mysqldump: 'mysqldump',
  mysql: 'mysql',
  backupDir: 'C:\\FXServer\\backups',
  db: { host: '127.0.0.1', port: 3306, user: 'root', password: '', database: 'rp' },
};

function load(): typeof defaults {
  try {
    const raw = localStorage.getItem(KEY);
    if (raw) {
      const saved = JSON.parse(raw);
      return { ...defaults, ...saved, db: { ...defaults.db, ...saved.db } };
    }
  } catch {
    // Corrupt or unavailable storage: fall back to defaults.
  }
  return structuredClone(defaults);
}

export const settings = reactive(load());

watch(
  settings,
  () => {
    try {
      // The DB password is never persisted.
      const safe = { ...settings, db: { ...settings.db, password: '' } };
      localStorage.setItem(KEY, JSON.stringify(safe));
    } catch {
      // Persistence is a convenience only.
    }
  },
  { deep: true },
);
