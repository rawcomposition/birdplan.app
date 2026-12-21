CREATE TABLE system_samples (
  sampled_at TEXT PRIMARY KEY NOT NULL,
  cpu_percent REAL NOT NULL,
  process_cpu_percent REAL NOT NULL,
  load_1m REAL,
  memory_used_bytes INTEGER NOT NULL,
  memory_total_bytes INTEGER NOT NULL,
  process_memory_bytes INTEGER NOT NULL,
  disk_used_bytes INTEGER,
  disk_total_bytes INTEGER,
  database_bytes INTEGER NOT NULL,
  network_rx_bytes_per_sec REAL NOT NULL,
  network_tx_bytes_per_sec REAL NOT NULL
) WITHOUT ROWID;
