#!/bin/bash
set -e

# Load environment variables from .env if present
if [ -f "/.env" ]; then
  set -a
  source /.env
  set +a
fi

ES_HOST="http://elasticsearch:9200"
REPO_NAME="es_s3_backup_repo"
SNAPSHOT_NAME="snapshot_$(date +%Y_%m_%d_%H_%M)"
LOCAL_REPO_PATH="/snapshots"
# Path as seen by Elasticsearch container
ES_REPO_PATH="/usr/share/elasticsearch/snapshots"
ENVIRONMENT="${BRANCH_ENV:-dev}"
TIMESTAMP="$(date +%Y-%m-%d_%H-%M)"
S3_BACKUP_BUCKET_NAME="${S3_BACKUP_BUCKET_NAME}"

echo "[$(date)] Starting Elasticsearch snapshot: $SNAPSHOT_NAME" 

# Trigger snapshot API
curl -s -X PUT "$ES_HOST/_snapshot/$REPO_NAME" -H 'Content-Type: application/json' -d "{
  \"type\": \"fs\",
  \"settings\": {
    \"location\": \"$ES_REPO_PATH\"
  }
}" || true

curl -s -X PUT "$ES_HOST/_snapshot/$REPO_NAME/$SNAPSHOT_NAME?wait_for_completion=true"

aws s3 sync "$LOCAL_REPO_PATH" "s3://$S3_BACKUP_BUCKET_NAME/elasticsearch-dumps/$ENVIRONMENT/$TIMESTAMP/"


echo "[INFO] Backup completed and uploaded to S3 at $(date)"

# Delete snapshot from Elasticsearch to free local disk
curl -s -X DELETE "$ES_HOST/_snapshot/$REPO_NAME/$SNAPSHOT_NAME"

echo "[INFO] Snapshot $SNAPSHOT_NAME deleted from Elasticsearch (local cleanup done)."