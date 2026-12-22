CREATE TABLE IF NOT EXISTS users (
  uuid      TEXT PRIMARY KEY,
  name      TEXT NOT NULL,
  cape      TEXT,
  hat       TEXT,
  wings     TEXT,
  aura      TEXT,
  created   INTEGER NOT NULL,
  last_seen INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS capes (
  id      TEXT PRIMARY KEY,
  png     BLOB NOT NULL,
  w       INTEGER NOT NULL,
  h       INTEGER NOT NULL,
  frames  INTEGER NOT NULL,
  delay   INTEGER NOT NULL,
  owner   TEXT NOT NULL,
  created INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS capes_owner ON capes (owner, created);

CREATE TABLE IF NOT EXISTS unlocks (
  uuid    TEXT NOT NULL,
  id      TEXT NOT NULL,
  created INTEGER NOT NULL,
  PRIMARY KEY (uuid, id)
);

CREATE TABLE IF NOT EXISTS presets (
  slug  TEXT PRIMARY KEY,
  name  TEXT NOT NULL,
  cape  TEXT NOT NULL,
  sort  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS badge_requests (
  id         TEXT PRIMARY KEY,
  discord    TEXT NOT NULL,
  name       TEXT NOT NULL,
  badge      TEXT NOT NULL,
  colors     TEXT NOT NULL,
  details    TEXT NOT NULL,
  image      BLOB,
  image_type TEXT,
  source     TEXT NOT NULL,
  ip         TEXT NOT NULL,
  status     TEXT NOT NULL DEFAULT 'new',
  created    INTEGER NOT NULL,
  posted     INTEGER NOT NULL DEFAULT 0,
  design     TEXT,
  preview    BLOB,
  pair_of    TEXT
);

CREATE INDEX IF NOT EXISTS badge_requests_ip ON badge_requests (ip, created);
CREATE INDEX IF NOT EXISTS badge_requests_discord ON badge_requests (discord, status);
CREATE INDEX IF NOT EXISTS badge_requests_posted ON badge_requests (posted, created);
CREATE INDEX IF NOT EXISTS badge_requests_pair ON badge_requests (pair_of);

CREATE TABLE IF NOT EXISTS badge_hidden (
  user_id TEXT PRIMARY KEY,
  updated INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS badge_prefs (
  user_id TEXT PRIMARY KEY,
  hidden  TEXT NOT NULL,
  ip      TEXT NOT NULL,
  updated INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS badge_prefs_ip ON badge_prefs (ip, updated);

CREATE TABLE IF NOT EXISTS breakage_builds (
  build   INTEGER PRIMARY KEY,
  first   INTEGER NOT NULL,
  posted  TEXT NOT NULL DEFAULT '[]',
  message TEXT
);

CREATE TABLE IF NOT EXISTS breakage_reports (
  build   INTEGER NOT NULL,
  plugin  TEXT NOT NULL,
  ip      TEXT NOT NULL,
  created INTEGER NOT NULL,
  PRIMARY KEY (build, plugin, ip)
);

CREATE INDEX IF NOT EXISTS breakage_reports_ip ON breakage_reports (ip, created);

CREATE TABLE IF NOT EXISTS now_playing (
  id      TEXT PRIMARY KEY,
  data    TEXT NOT NULL,
  updated INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS badge_shares (
  id         TEXT PRIMARY KEY,
  requester  TEXT NOT NULL,
  owner      TEXT NOT NULL,
  badge      TEXT NOT NULL,
  badge_name TEXT NOT NULL,
  pair       TEXT,
  pair_name  TEXT,
  note       TEXT NOT NULL,
  status     TEXT NOT NULL DEFAULT 'pending',
  created    INTEGER NOT NULL,
  decided    INTEGER NOT NULL DEFAULT 0,
  posted     INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS badge_shares_requester ON badge_shares (requester, created);
CREATE INDEX IF NOT EXISTS badge_shares_owner ON badge_shares (owner, status);
CREATE INDEX IF NOT EXISTS badge_shares_pending ON badge_shares (status, posted, created);

CREATE TABLE IF NOT EXISTS badge_share_optout (
  user_id TEXT PRIMARY KEY,
  updated INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS role_badges (
  key        TEXT PRIMARY KEY,
  data       TEXT NOT NULL,
  updated    INTEGER NOT NULL,
  updated_by TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS friends (
  requester TEXT NOT NULL,
  target    TEXT NOT NULL,
  status    TEXT NOT NULL DEFAULT 'pending',
  created   INTEGER NOT NULL,
  accepted  INTEGER,
  PRIMARY KEY (requester, target)
);

CREATE UNIQUE INDEX IF NOT EXISTS friends_pair ON friends (MIN(requester, target), MAX(requester, target));
CREATE INDEX IF NOT EXISTS friends_target ON friends (target, status);

CREATE TABLE IF NOT EXISTS friend_blocks (
  uuid    TEXT NOT NULL,
  blocked TEXT NOT NULL,
  created INTEGER NOT NULL,
  PRIMARY KEY (uuid, blocked)
);

CREATE INDEX IF NOT EXISTS friend_blocks_blocked ON friend_blocks (blocked);

CREATE TABLE IF NOT EXISTS friend_sends (
  uuid  TEXT PRIMARY KEY,
  since INTEGER NOT NULL,
  sent  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS presence (
  uuid    TEXT PRIMARY KEY,
  state   TEXT NOT NULL,
  server  TEXT,
  version TEXT,
  loader  TEXT,
  since   INTEGER NOT NULL,
  updated INTEGER NOT NULL
);
