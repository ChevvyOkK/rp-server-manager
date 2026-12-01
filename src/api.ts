import { invoke } from '@tauri-apps/api/core';

export interface ProcStats {
  cpu_percent: number;
  memory_bytes: number;
  memory_human: string;
}
export interface Status {
  running: boolean;
  pid: number | null;
  stats: ProcStats | null;
}
export interface LogLine {
  id: number;
  text: string;
  level: 'error' | 'warn' | 'info';
}
export interface Issue {
  line: number;
  severity: 'error' | 'warning';
  message: string;
}
export interface DbParams {
  host: string;
  port: number;
  user: string;
  password: string;
  database: string;
}

export const api = {
  startServer: (exe: string, cwd: string, args: string) =>
    invoke<number>('start_server', { exe, cwd, args }),
  stopServer: () => invoke<void>('stop_server'),
  status: () => invoke<Status>('server_status'),
  logs: (filter: string, sinceId: number) => invoke<LogLine[]>('get_logs', { filter, sinceId }),
  clearLogs: () => invoke<void>('clear_logs'),
  readConfig: (path: string) => invoke<string>('read_config', { path }),
  validateConfig: (text: string) => invoke<Issue[]>('validate_config', { text }),
  saveConfig: (path: string, text: string) => invoke<Issue[]>('save_config', { path, text }),
  backup: (mysqldump: string, params: DbParams, outDir: string) =>
    invoke<string>('backup_db', { mysqldump, params, outDir }),
  restore: (mysql: string, params: DbParams, dumpFile: string) =>
    invoke<void>('restore_db', { mysql, params, dumpFile }),
};
