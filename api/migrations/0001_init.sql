CREATE TABLE users (
  id TEXT PRIMARY KEY NOT NULL,
  name TEXT,
  email TEXT NOT NULL,
  photo_url TEXT,
  lifelist TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(lifelist)),
  lifelist_updated_at TEXT,
  exceptions TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(exceptions)),
  dismissed_notice_id TEXT,
  last_active_at TEXT,
  last_authenticated_at TEXT,
  is_admin BOOLEAN NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX users_email ON users (email);

CREATE TABLE sessions (
  id TEXT PRIMARY KEY NOT NULL,
  secret_hash TEXT NOT NULL,
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  last_active_at TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  user_agent TEXT,
  ip TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX sessions_user_id ON sessions (user_id);
CREATE INDEX sessions_expires_at ON sessions (expires_at);

CREATE TABLE otp_codes (
  id TEXT PRIMARY KEY NOT NULL,
  email TEXT NOT NULL,
  code_hash TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  consumed_at TEXT,
  ip TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX otp_codes_email_created_at ON otp_codes (email, created_at DESC);
CREATE INDEX otp_codes_expires_at ON otp_codes (expires_at);

CREATE TABLE magic_links (
  id TEXT PRIMARY KEY NOT NULL,
  token_hash TEXT NOT NULL,
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  expires_at TEXT NOT NULL,
  consumed_at TEXT,
  created_by_user_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX magic_links_token_hash ON magic_links (token_hash);
CREATE INDEX magic_links_expires_at ON magic_links (expires_at);

CREATE TABLE rate_limits (
  action TEXT NOT NULL,
  scope_type TEXT NOT NULL,
  scope_value TEXT NOT NULL,
  window_ms INTEGER NOT NULL,
  window_start_at TEXT NOT NULL,
  count INTEGER NOT NULL DEFAULT 0,
  expires_at TEXT NOT NULL,
  PRIMARY KEY (action, scope_type, scope_value, window_ms, window_start_at)
) WITHOUT ROWID;
CREATE INDEX rate_limits_expires_at ON rate_limits (expires_at);

CREATE TABLE logs (
  id TEXT PRIMARY KEY NOT NULL,
  type TEXT NOT NULL,
  email TEXT,
  user_id TEXT,
  ip TEXT,
  data TEXT CHECK (data IS NULL OR json_valid(data)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX logs_type_created_at ON logs (type, created_at DESC);
CREATE INDEX logs_created_at ON logs (created_at DESC);

CREATE TABLE trips (
  id TEXT PRIMARY KEY NOT NULL,
  owner_id TEXT NOT NULL,
  owner_name TEXT,
  is_public BOOLEAN NOT NULL DEFAULT 1,
  name TEXT NOT NULL,
  region TEXT NOT NULL,
  custom_area TEXT CHECK (custom_area IS NULL OR json_valid(custom_area)),
  bounds_min_x REAL NOT NULL,
  bounds_max_x REAL NOT NULL,
  bounds_min_y REAL NOT NULL,
  bounds_max_y REAL NOT NULL,
  itinerary TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(itinerary)),
  start_date TEXT,
  end_date TEXT,
  start_month INTEGER NOT NULL,
  end_month INTEGER NOT NULL,
  img_url TEXT,
  target_stars TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(target_stars)),
  target_notes TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(target_notes)),
  share_code TEXT,
  share_code_created_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX trips_owner_id ON trips (owner_id);
CREATE INDEX trips_created_at ON trips (created_at DESC, id DESC);
CREATE UNIQUE INDEX trips_share_code ON trips (share_code) WHERE share_code IS NOT NULL;

CREATE TABLE trip_hotspots (
  seq INTEGER PRIMARY KEY,
  trip_id TEXT NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
  id TEXT NOT NULL,
  name TEXT NOT NULL,
  original_name TEXT,
  lat REAL NOT NULL,
  lng REAL NOT NULL,
  notes TEXT,
  species INTEGER,
  checklists INTEGER,
  deleted_at TEXT,
  favs TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(favs))
);
CREATE UNIQUE INDEX trip_hotspots_trip_id_id ON trip_hotspots (trip_id, id);
CREATE INDEX trip_hotspots_trip_id_seq ON trip_hotspots (trip_id, seq);

CREATE TABLE trip_markers (
  seq INTEGER PRIMARY KEY,
  trip_id TEXT NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
  id TEXT NOT NULL,
  name TEXT NOT NULL,
  lat REAL NOT NULL,
  lng REAL NOT NULL,
  notes TEXT,
  icon TEXT,
  place_id TEXT,
  place_type TEXT,
  osm_type TEXT,
  osm_id INTEGER
);
CREATE UNIQUE INDEX trip_markers_trip_id_id ON trip_markers (trip_id, id);
CREATE INDEX trip_markers_trip_id_seq ON trip_markers (trip_id, seq);

CREATE TABLE participants (
  id TEXT PRIMARY KEY NOT NULL,
  trip_id TEXT NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
  status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('pending', 'active')),
  user_id TEXT,
  email TEXT,
  name TEXT,
  list_mode TEXT NOT NULL DEFAULT 'world' CHECK (list_mode IN ('world', 'custom')),
  lifelist TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(lifelist)),
  lifelist_updated_at TEXT,
  is_owner BOOLEAN NOT NULL DEFAULT 0,
  invite_token TEXT,
  invite_expires_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX participants_trip_id_created_at ON participants (trip_id, created_at);
CREATE INDEX participants_user_id ON participants (user_id);
CREATE UNIQUE INDEX participants_trip_id_user_id ON participants (trip_id, user_id) WHERE user_id IS NOT NULL;
CREATE UNIQUE INDEX participants_trip_id_email ON participants (trip_id, email) WHERE email IS NOT NULL;
CREATE UNIQUE INDEX participants_invite_token ON participants (invite_token) WHERE invite_token IS NOT NULL;

CREATE TABLE integration_tokens (
  id TEXT PRIMARY KEY NOT NULL,
  trip_id TEXT NOT NULL REFERENCES trips (id) ON DELETE CASCADE,
  type TEXT NOT NULL CHECK (type IN ('openbirding')),
  last_used_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX integration_tokens_trip_id_created_at ON integration_tokens (trip_id, created_at DESC);

CREATE TABLE saved_hotspots (
  id TEXT PRIMARY KEY NOT NULL,
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  hotspot_id TEXT NOT NULL,
  name TEXT NOT NULL,
  lat REAL NOT NULL,
  lng REAL NOT NULL,
  species INTEGER,
  notes TEXT,
  list_ids TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(list_ids)),
  deleted_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX saved_hotspots_user_id_hotspot_id ON saved_hotspots (user_id, hotspot_id);

CREATE TABLE hotspot_lists (
  id TEXT PRIMARY KEY NOT NULL,
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  last_used_at TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX hotspot_lists_user_id ON hotspot_lists (user_id, last_used_at DESC, created_at);

CREATE TABLE hidden_hotspots (
  id TEXT PRIMARY KEY NOT NULL,
  user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  hotspot_id TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE UNIQUE INDEX hidden_hotspots_user_id_hotspot_id ON hidden_hotspots (user_id, hotspot_id);
