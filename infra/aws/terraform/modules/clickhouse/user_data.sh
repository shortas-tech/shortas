#!/bin/bash
set -e

# Update system
yum update -y

# Install required packages
yum install -y yum-utils device-mapper-persistent-data lvm2

# Add ClickHouse repository
yum-config-manager --add-repo https://packages.clickhouse.com/rpm/clickhouse.repo

# Install ClickHouse, pinned: storage and setting defaults change between releases.
yum install -y clickhouse-server-${clickhouse_version} clickhouse-client-${clickhouse_version}

# Wait for data volume to be attached
while [ ! -e ${data_volume_device} ]; do
  echo "Waiting for data volume..."
  sleep 5
done

# Format and mount data volume (only if not already formatted)
if ! blkid ${data_volume_device}; then
  mkfs -t ext4 ${data_volume_device}
fi

mkdir -p /var/lib/clickhouse
mount ${data_volume_device} /var/lib/clickhouse

# Add to fstab for persistence
echo "${data_volume_device} /var/lib/clickhouse ext4 defaults,nofail 0 2" >> /etc/fstab

# Set permissions
chown -R clickhouse:clickhouse /var/lib/clickhouse

# Configure ClickHouse
cat > /etc/clickhouse-server/config.d/custom.xml <<EOF
<clickhouse>
    <logger>
        <level>information</level>
        <log>/var/log/clickhouse-server/clickhouse-server.log</log>
        <errorlog>/var/log/clickhouse-server/clickhouse-server.err.log</errorlog>
        <size>100M</size>
        <count>10</count>
    </logger>

    <http_port>8123</http_port>
    <tcp_port>9000</tcp_port>
    <listen_host>0.0.0.0</listen_host>
    <keep_alive_timeout>3</keep_alive_timeout>

    <path>/var/lib/clickhouse/</path>
    <tmp_path>/var/lib/clickhouse/tmp/</tmp_path>
    <user_files_path>/var/lib/clickhouse/user_files/</user_files_path>

    <users_config>users.xml</users_config>
    <default_profile>default</default_profile>
    <default_database>default</default_database>
</clickhouse>
EOF

# The same tuning as redirect/clickhouse/config.d/tuning.xml, except memory:
# this instance runs ClickHouse alone, so it may use most of its RAM.
cat > /etc/clickhouse-server/config.d/tuning.xml <<EOF
<clickhouse>
    <max_server_memory_usage_to_ram_ratio>0.8</max_server_memory_usage_to_ram_ratio>
    <max_concurrent_queries>50</max_concurrent_queries>

    <mark_cache_size>536870912</mark_cache_size>
    <index_mark_cache_size>134217728</index_mark_cache_size>
    <uncompressed_cache_size>0</uncompressed_cache_size>

    <query_log>
        <database>system</database>
        <table>query_log</table>
        <ttl>event_date + INTERVAL 7 DAY DELETE</ttl>
        <flush_interval_milliseconds>7500</flush_interval_milliseconds>
    </query_log>
    <part_log>
        <database>system</database>
        <table>part_log</table>
        <ttl>event_date + INTERVAL 7 DAY DELETE</ttl>
        <flush_interval_milliseconds>7500</flush_interval_milliseconds>
    </part_log>
    <metric_log>
        <database>system</database>
        <table>metric_log</table>
        <ttl>event_date + INTERVAL 7 DAY DELETE</ttl>
        <flush_interval_milliseconds>7500</flush_interval_milliseconds>
        <collect_interval_milliseconds>10000</collect_interval_milliseconds>
    </metric_log>
    <error_log>
        <database>system</database>
        <table>error_log</table>
        <ttl>event_date + INTERVAL 7 DAY DELETE</ttl>
        <flush_interval_milliseconds>7500</flush_interval_milliseconds>
    </error_log>

    <trace_log remove="1"/>
    <text_log remove="1"/>
    <asynchronous_metric_log remove="1"/>
    <opentelemetry_span_log remove="1"/>
    <processors_profile_log remove="1"/>
    <session_log remove="1"/>
    <query_views_log remove="1"/>
    <query_thread_log remove="1"/>
    <latency_log remove="1"/>
    <query_metric_log remove="1"/>
    <blob_storage_log remove="1"/>
    <background_schedule_pool_log remove="1"/>
</clickhouse>
EOF

# Migrations name the policy 'tiered' and its volume 'cold'. Here both are
# directories on the data volume; backups go to S3.
mkdir -p /var/lib/clickhouse/cold
chown clickhouse:clickhouse /var/lib/clickhouse/cold
cat > /etc/clickhouse-server/config.d/storage.xml <<EOF
<clickhouse>
    <storage_configuration>
        <disks>
            <cold_local>
                <type>local</type>
                <path>/var/lib/clickhouse/cold/</path>
            </cold_local>
        </disks>
        <policies>
            <tiered>
                <volumes>
                    <hot><disk>default</disk></hot>
                    <cold>
                        <disk>cold_local</disk>
                        <perform_ttl_move_on_insert>0</perform_ttl_move_on_insert>
                    </cold>
                </volumes>
            </tiered>
        </policies>
    </storage_configuration>
    <!-- Backups authenticate with the instance role, not stored keys. -->
    <s3>
        <backups>
            <endpoint>https://${s3_backup_bucket}.s3.${region}.amazonaws.com/</endpoint>
            <use_environment_credentials>1</use_environment_credentials>
        </backups>
    </s3>
</clickhouse>
EOF

# The default user, reachable only from inside the VPC
cat > /etc/clickhouse-server/users.d/custom.xml <<EOF
<clickhouse>
    <users>
        <default>
            <password>${clickhouse_password}</password>
            <networks>
                <ip>${allowed_cidr}</ip>
                <ip>127.0.0.1</ip>
                <ip>::1</ip>
            </networks>
            <profile>default</profile>
            <quota>default</quota>
            <access_management>1</access_management>
        </default>
    </users>
</clickhouse>
EOF

# Start ClickHouse. The schema comes from
# redirect/click-aggregator-api/migrations (apply_migrations.sh), not from here.
systemctl enable clickhouse-server
systemctl start clickhouse-server

# Install CloudWatch agent for metrics
yum install -y amazon-cloudwatch-agent

cat > /opt/aws/amazon-cloudwatch-agent/etc/amazon-cloudwatch-agent.json <<EOF
{
    "agent": {
        "metrics_collection_interval": 60,
        "run_as_user": "root"
    },
    "metrics": {
        "namespace": "CWAgent",
        "metrics_collected": {
            "cpu": {
                "measurement": ["cpu_usage_active"],
                "metrics_collection_interval": 60,
                "totalcpu": true
            },
            "disk": {
                "measurement": ["disk_used_percent"],
                "metrics_collection_interval": 60,
                "resources": ["/var/lib/clickhouse"]
            },
            "mem": {
                "measurement": ["mem_used_percent"],
                "metrics_collection_interval": 60
            }
        }
    }
}
EOF

systemctl enable amazon-cloudwatch-agent
systemctl start amazon-cloudwatch-agent

# Nightly backup, the same scheme as
# redirect/click-aggregator-api/scripts/backup_clickhouse.sh: a full backup on
# Sunday (or when there is none) starts a weekly chain under
# s3://bucket/clickhouse/<YYYYMMDD>/, other nights add an incremental on top of
# the chain's newest backup, and the newest 4 chains are kept. Credentials
# come from the instance role (see the <s3><backups> endpoint above).
# The heredoc is quoted: only Terraform fills in values here, the shell
# variables are the cron script's own.
cat > /etc/cron.daily/clickhouse-backup <<'EOF'
#!/bin/bash
set -euo pipefail
exec >> /var/log/clickhouse-backup.log 2>&1

BUCKET="${s3_backup_bucket}"
BASE_URL="https://${s3_backup_bucket}.s3.${region}.amazonaws.com/clickhouse"
KEEP_CHAINS=4

log() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $*"; }
trap 'log "Backup failed at line $LINENO"' ERR
q() { clickhouse-client --password "${clickhouse_password}" --query "$1"; }
# Directory names under s3://bucket/clickhouse/$1, oldest first.
dirs() {
    { aws s3 ls "s3://$BUCKET/clickhouse/$1" 2>/dev/null || true; } \
        | awk '$1 == "PRE" { sub(/\/$/, "", $2); print $2 }' | sort
}

chain=$(dirs "" | tail -n 1)
if [ -z "$chain" ] || [ "$(date -u +%u)" = "7" ]; then
    chain=$(date -u +%Y%m%d)
fi
last=$(dirs "$chain/" | tail -n 1)
if [ -z "$last" ]; then
    name="$chain/full"
    settings=""
else
    name="$chain/incr-$(date -u +%Y%m%dT%H%M%S)"
    settings=" SETTINGS base_backup = S3('$BASE_URL/$chain/$last')"
fi

log "Backing up shortas to clickhouse/$name"
# A part move can remove a part the backup is still reading.
q "SYSTEM STOP MOVES"
trap 'q "SYSTEM START MOVES"' EXIT
q "BACKUP DATABASE shortas TO S3('$BASE_URL/$name')$settings" > /dev/null
log "Backup created"

excess=$(( $(dirs "" | wc -l) - KEEP_CHAINS ))
if [ "$excess" -gt 0 ]; then
    for old in $(dirs "" | head -n "$excess"); do
        log "Deleting old chain $old"
        aws s3 rm --recursive --quiet "s3://$BUCKET/clickhouse/$old/"
    done
fi
EOF
# Root only: the script holds the ClickHouse password.
chmod 700 /etc/cron.daily/clickhouse-backup

echo "ClickHouse setup complete"
