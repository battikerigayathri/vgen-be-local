#!/bin/bash
set -e

LOGDIR=/home/ec2-user/logs
mkdir -p "$LOGDIR"
sudo chown ec2-user:ec2-user "$LOGDIR"
LOGFILE="$LOGDIR/docker-build-$(date +%Y%m%d_%H%M%S).log"

# Copy env
#cp /home/ec2-user/.env /home/ec2-user/myapp/

sudo cp /home/ec2-user/api_keys.json /home/ec2-user/myapp/

sudo docker builder prune -f
# Run docker-compose
sudo docker-compose up --build -d 2>&1 \
  | while IFS= read -r line; do
      # Prefix with timestamp and echo
      echo "$(date '+%Y-%m-%d %H:%M:%S')  $line"
    done \
  | tee -a "$LOGFILE"

# Stop and cleanup docker
sudo docker stop $(sudo docker ps -aq) || true
sudo docker system prune --force || true

# Restart containers (if needed)
sudo docker-compose up -d

sleep 20

sudo docker restart tantra

sleep 20

sudo docker restart tantra