#!/usr/bin/env bash
set -euo pipefail

APP_DIR="$HOME/Library/Application Support/AISalesOS"
DB_FILE="$APP_DIR/database/sales-os.sqlite"
BACKUP_DIR="$APP_DIR/database/backups"
STAMP="$(date -u +%Y%m%dT%H%M%SZ)"

if [[ ! -f "$DB_FILE" ]]; then
  echo "No database found at $DB_FILE"
  exit 1
fi

mkdir -p "$BACKUP_DIR"
sqlite3 "$DB_FILE" "VACUUM INTO '$BACKUP_DIR/sales-os-$STAMP.sqlite';"
echo "Backup created: $BACKUP_DIR/sales-os-$STAMP.sqlite"
