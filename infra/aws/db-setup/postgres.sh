#!/bin/bash
# Creates the services' PostgreSQL users, with the passwords the services have.
# The Management API's user owns the database and creates the tables.
#
# Needs PGHOST, PGDATABASE, PGUSER and PGPASSWORD of the administrator, and
# API_PASSWORD, NOTIFICATIONS_PASSWORD and BILLING_PASSWORD.
set -euo pipefail
export PGSSLMODE="${PGSSLMODE:-require}" PGCONNECT_TIMEOUT=15 PGOPTIONS="-c client_min_messages=warning"

sql() { psql -X -q -A -t -v ON_ERROR_STOP=1 "$@"; }

# Creates a user, or gives an existing one its current password. A password
# that already works is left alone. psql reads it from its own environment, so
# that it isn't on the command line.
user() {
  local name="$1"
  export USER_PASSWORD="$2"
  if [ "$(sql -v name="$name" <<< "SELECT count(*) FROM pg_roles WHERE rolname = :'name'")" = 0 ]; then
    sql -v name="$name" <<< $'\\set password `printf %s "$USER_PASSWORD"`\nCREATE ROLE :"name" LOGIN PASSWORD :\'password\''
    echo "$name: created"
  elif PGUSER="$name" PGPASSWORD="$USER_PASSWORD" sql -c "SELECT 1" > /dev/null 2>&1; then
    echo "$name: unchanged"
  else
    sql -v name="$name" <<< $'\\set password `printf %s "$USER_PASSWORD"`\nALTER ROLE :"name" LOGIN PASSWORD :\'password\''
    echo "$name: new password"
  fi
}

echo "PostgreSQL users of $PGDATABASE on $PGHOST"
user shortas_api "$API_PASSWORD"
user shortas_notifications "$NOTIFICATIONS_PASSWORD"
user shortas_billing "$BILLING_PASSWORD"

# The administrator isn't a superuser, so it needs the role to give it things.
sql -v database="$PGDATABASE" <<'SQL'
GRANT shortas_api TO CURRENT_USER;
SELECT format('ALTER DATABASE %I OWNER TO shortas_api', datname) FROM pg_database
  WHERE datname = :'database' AND pg_get_userbyid(datdba) <> 'shortas_api' \gexec
SET ROLE shortas_api;
GRANT USAGE ON SCHEMA public TO shortas_notifications, shortas_billing;
SQL

# Tables other services may use. The Management API creates them when it starts.
missing=0
access() {
  local table="$1" rights="$2" name="$3"
  if [ "$(sql <<< "SELECT to_regclass('public.$table') IS NOT NULL")" = t ]; then
    sql <<< "SET ROLE shortas_api; GRANT $rights ON public.$table TO $name;"
    echo "$name: $rights on $table"
  else
    echo "$name: $table does not exist yet"
    missing=1
  fi
}
access notifications "SELECT, INSERT, UPDATE" shortas_notifications
access users "SELECT" shortas_notifications
access subscriptions "SELECT, INSERT, UPDATE" shortas_billing
access plans "SELECT" shortas_billing
access plan_entitlements "SELECT" shortas_billing
access users "SELECT, UPDATE (plan_id, updated_at)" shortas_billing
access outbox_messages "INSERT" shortas_billing

[ "$missing" = 0 ] || exit 3
