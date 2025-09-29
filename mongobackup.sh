#!/bin/bash

# Load environment variables from .env if present
if [ -f "/.env" ]; then
  set -a
  source /.env
  set +a
fi

DATE=$(date +%d_%m_%y_%H_%M)

ENVIRONMENT="${BRANCH_ENV:-dev}"
S3_BACKUP_BUCKET_NAME="${S3_BACKUP_BUCKET_NAME}"

# MongoDB host (container name or IP)
MONGO_HOST=mongodb
MONGO_PORT=27017

# Dump MongoDB
mongodump --host $MONGO_HOST --port $MONGO_PORT --out /tmp/mongodump_$DATE

# Upload to S3
aws s3 mv /tmp/mongodump_$DATE/ s3://$S3_BACKUP_BUCKET_NAME/mongodb-dumps/$ENVIRONMENT/mongodump_$DATE/ --recursive

# Clean up
rm -rf /tmp/mongodump_$DATE


## example restore process ##
# aws s3 cp s3://resai-backup-bucket/mongodb-dumps/sit/mongodump_09_09_25_14_30 /tmp/mongodump/mongodump_09_09_25_14_30 --recursive

#mongorestore --host mongodb --port 27017 /tmp/mongodump