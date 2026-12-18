#!/bin/bash
set -euo pipefail

# Make the people in ADMIN_EMAILS system administrators on AWS by adding
# them to the Cognito group "admin" (the admin panel and the API read it
# from the `cognito:groups` claim).
#
# Usage: ADMIN_EMAILS="ana@example.com,joe@example.com" ./grant-admins.sh <environment>
#
# Only adds, never removes, and is safe to re-run. Each person must have
# signed up first. A new member gets administrator access when their access
# token is next refreshed (within an hour); remove someone with
#   aws cognito-idp admin-remove-user-from-group --user-pool-id <id> --username <user> --group-name admin
#
# The user pool id comes from the environment's Terraform outputs; set
# USER_POOL_ID to skip Terraform.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
GROUP="admin"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m'

log_info() { echo -e "${GREEN}[INFO]${NC} $1"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error() { echo -e "${RED}[ERROR]${NC} $1"; }

usage() {
    echo "Usage: ADMIN_EMAILS=\"a@example.com,b@example.com\" $0 <environment>"
    echo ""
    echo "  environment    dev, prod or budget"
    echo "  ADMIN_EMAILS   comma- or space-separated emails to add to the Cognito group '${GROUP}'"
    echo "  USER_POOL_ID   optional: the user pool id, instead of reading Terraform outputs"
    exit 1
}

ENVIRONMENT="${1:-}"
case "${ENVIRONMENT}" in
    dev|prod|budget) ;;
    *) log_error "Environment must be dev, prod or budget"; usage ;;
esac

EMAILS="${ADMIN_EMAILS:-}"
if [[ -z "${EMAILS//[ ,]/}" ]]; then
    log_error "ADMIN_EMAILS is empty"
    usage
fi

POOL="${USER_POOL_ID:-}"
if [[ -z "${POOL}" ]]; then
    POOL=$(terraform -chdir="${SCRIPT_DIR}/../terraform/environments/${ENVIRONMENT}" output -raw cognito_user_pool_id 2>/dev/null || echo "")
fi
if [[ -z "${POOL}" ]]; then
    log_error "Could not read cognito_user_pool_id from Terraform; set USER_POOL_ID"
    exit 1
fi
log_info "User pool: ${POOL}"

granted=0
already=0
missing=0
for email in ${EMAILS//,/ }; do
    # Usernames in this pool are not the email: find the user by it.
    username=$(aws cognito-idp list-users \
        --user-pool-id "${POOL}" \
        --filter "email = \"${email}\"" \
        --query 'Users[0].Username' \
        --output text)
    if [[ -z "${username}" || "${username}" == "None" ]]; then
        log_warn "${email}: no Cognito user with this email yet (they must sign up first)"
        missing=$((missing + 1))
        continue
    fi

    groups=$(aws cognito-idp admin-list-groups-for-user \
        --user-pool-id "${POOL}" \
        --username "${username}" \
        --query 'Groups[].GroupName' \
        --output text)
    if [[ " ${groups} " == *[[:space:]]"${GROUP}"[[:space:]]* ]]; then
        log_info "${email}: already in '${GROUP}'"
        already=$((already + 1))
        continue
    fi

    aws cognito-idp admin-add-user-to-group \
        --user-pool-id "${POOL}" \
        --username "${username}" \
        --group-name "${GROUP}"
    log_info "${email}: added to '${GROUP}'"
    granted=$((granted + 1))
done

log_info "Done: ${granted} added, ${already} already administrators, ${missing} not signed up"
[[ "${missing}" -eq 0 ]]
