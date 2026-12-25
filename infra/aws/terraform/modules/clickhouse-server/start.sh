#!/bin/bash
# Runs once, when the instance is created. Terraform fills in names only; the
# password is read from Secrets Manager.
set -euo pipefail

# ── Data volume ──
# By its ID, because device names change between instance types.
device=/dev/disk/by-id/nvme-Amazon_Elastic_Block_Store_$(echo "${volume_id}" | tr -d -)
until [ -e "$device" ]; do sleep 2; done
# Formatted only when empty: it comes with its data after a replacement.
if [ "$(blkid -o value -s TYPE "$device" || true)" = "" ]; then
  mkfs.xfs "$device"
fi
mkdir -p /var/lib/clickhouse
echo "$device /var/lib/clickhouse xfs defaults,nofail 0 2" >> /etc/fstab
systemctl daemon-reload
mount /var/lib/clickhouse
# Never start on the small root disk.
mountpoint -q /var/lib/clickhouse

# ── ClickHouse ──
cat > /etc/yum.repos.d/clickhouse.repo <<'REPO'
[clickhouse-lts]
name=ClickHouse
baseurl=https://packages.clickhouse.com/rpm/lts/
gpgkey=https://packages.clickhouse.com/rpm/lts/repodata/repomd.xml.key
gpgcheck=0
repo_gpgcheck=1
enabled=1
REPO
dnf install -y "clickhouse-server-${version}" "clickhouse-client-${version}" cronie amazon-cloudwatch-agent
# The user's number can differ from the previous instance's.
chown -R clickhouse:clickhouse /var/lib/clickhouse
install -d /etc/systemd/system/clickhouse-server.service.d
cat > /etc/systemd/system/clickhouse-server.service.d/data.conf <<'UNIT'
[Unit]
RequiresMountsFor=/var/lib/clickhouse
UNIT

cat > /etc/clickhouse-server/config.d/network.xml <<'XML'
<clickhouse>
    <listen_host>0.0.0.0</listen_host>
</clickhouse>
XML

cat > /etc/clickhouse-server/config.d/tuning.xml <<'XML'
${tuning}
XML

# Migrations name the policy 'tiered' and its volume 'cold', which is S3 here.
# Credentials are the instance's role.
cat > /etc/clickhouse-server/config.d/storage.xml <<'XML'
<clickhouse>
    <storage_configuration>
        <disks>
            <cold_s3>
                <type>s3</type>
                <endpoint>https://${cold_bucket}.s3.${region}.amazonaws.com/data/</endpoint>
                <region>${region}</region>
                <use_environment_credentials>1</use_environment_credentials>
                <metadata_path>/var/lib/clickhouse/disks/cold_s3/</metadata_path>
            </cold_s3>
        </disks>
        <policies>
            <tiered>
                <volumes>
                    <hot><disk>default</disk></hot>
                    <cold>
                        <disk>cold_s3</disk>
                        <perform_ttl_move_on_insert>0</perform_ttl_move_on_insert>
                    </cold>
                </volumes>
            </tiered>
        </policies>
    </storage_configuration>
    <s3>
        <backups>
            <endpoint>https://s3.${region}.amazonaws.com/${backup_bucket}/</endpoint>
            <region>${region}</region>
            <use_environment_credentials>1</use_environment_credentials>
        </backups>
    </s3>
</clickhouse>
XML

password=$(aws secretsmanager get-secret-value --region "${region}" --secret-id "${secret_id}" \
  --query SecretString --output text)
hash=$(printf '%s' "$password" | sha256sum | cut -d ' ' -f 1)
umask 077
cat > /etc/clickhouse-server/users.d/default.xml <<XML
<clickhouse>
    <users>
        <default>
            <password remove="1"/>
            <password_sha256_hex>$hash</password_sha256_hex>
            <networks replace="1"><ip>::/0</ip></networks>
            <access_management>1</access_management>
        </default>
    </users>
</clickhouse>
XML
umask 022
unset password
chown -R clickhouse:clickhouse /etc/clickhouse-server/users.d

# The schema comes from redirect/click-aggregator-api/migrations.
systemctl daemon-reload
systemctl enable --now clickhouse-server

# ── Backups ──
# The same scripts as on Hetzner, from redirect/click-aggregator-api/scripts,
# with the instance's role instead of keys.
install -d /opt/shortas
cat > /opt/shortas/backup_clickhouse.sh <<'BACKUP'
${backup}
BACKUP
cat > /opt/shortas/restore_clickhouse.sh <<'RESTORE'
${restore}
RESTORE
cat > /opt/shortas/env.sh <<'ENV'
export AWS_DEFAULT_REGION="${region}" CH_BACKUP_REGION="${region}"
export CH_BACKUP_ENDPOINT="https://s3.${region}.amazonaws.com" CH_BACKUP_BUCKET="${backup_bucket}"
CLICKHOUSE_PASSWORD=$(aws secretsmanager get-secret-value --secret-id "${secret_id}" --query SecretString --output text)
export CLICKHOUSE_PASSWORD
# When the last backup succeeded. On the data volume, so that it survives a
# new instance.
last_backup=/var/lib/clickhouse/.last-backup
ENV
cat > /usr/local/bin/clickhouse-backup <<'RUN'
#!/bin/bash
set -euo pipefail
exec >> /var/log/clickhouse-backup.log 2>&1
source /opt/shortas/env.sh
bash /opt/shortas/backup_clickhouse.sh
touch "$last_backup"
RUN
cat > /usr/local/bin/clickhouse-restore <<'RUN'
#!/bin/bash
set -euo pipefail
source /opt/shortas/env.sh
exec bash /opt/shortas/restore_clickhouse.sh "$@"
RUN
# Reported every hour, because an alarm on a daily signal would be late.
cat > /usr/local/bin/clickhouse-backup-age <<'RUN'
#!/bin/bash
set -euo pipefail
hours=$(( ($(date +%s) - $(stat -c %Y /var/lib/clickhouse/.last-backup)) / 3600 ))
aws cloudwatch put-metric-data --region "${region}" --namespace Shortas/ClickHouse \
  --metric-name backup_age_hours --dimensions "Name=${name}" --value "$hours"
RUN
chmod 700 /usr/local/bin/clickhouse-*backup* /usr/local/bin/clickhouse-restore
# A new environment has a day for its first backup.
[ -e /var/lib/clickhouse/.last-backup ] || touch /var/lib/clickhouse/.last-backup
cat > /etc/cron.d/clickhouse-backup <<'CRON'
15 3 * * * root /usr/local/bin/clickhouse-backup
5 * * * * root /usr/local/bin/clickhouse-backup-age 2>&1 | logger -t clickhouse-backup-age
CRON
systemctl enable --now crond
/usr/local/bin/clickhouse-backup-age || true

# ── Metrics ──
cat > /opt/aws/amazon-cloudwatch-agent/etc/amazon-cloudwatch-agent.json <<'JSON'
{
  "metrics": {
    "namespace": "Shortas/ClickHouse",
    "append_dimensions": { "InstanceId": "$${aws:InstanceId}" },
    "aggregation_dimensions": [["InstanceId"]],
    "metrics_collected": {
      "disk": { "measurement": ["used_percent"], "resources": ["/var/lib/clickhouse"], "drop_device": true },
      "mem": { "measurement": ["used_percent"] }
    }
  }
}
JSON
systemctl enable --now amazon-cloudwatch-agent
