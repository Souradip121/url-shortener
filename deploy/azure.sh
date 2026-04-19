#!/usr/bin/env bash
set -euo pipefail

# ── Config — edit these before running ────────────────────────────────────────
RG=url-shortener-rg
LOCATION=eastus
ACR=urlshorteneracr        # must be globally unique, lowercase, 5-50 chars
ENV=url-shortener-env
APP=url-shortener-app
PG_APP=url-shortener-pg
PG_PASSWORD=changeme       # rotate this via `az containerapp secret set` after deploy

# ── Resource group + container registry ───────────────────────────────────────
az group create --name "$RG" --location "$LOCATION"

az acr create \
  --name "$ACR" \
  --resource-group "$RG" \
  --sku Basic \
  --admin-enabled true

# ── Build and push image to ACR ───────────────────────────────────────────────
az acr build \
  --registry "$ACR" \
  --image url-shortener:latest \
  .

# ── Container Apps environment ────────────────────────────────────────────────
az containerapp env create \
  --name "$ENV" \
  --resource-group "$RG" \
  --location "$LOCATION"

# Resolve the environment's default domain for internal FQDNs
ENV_DOMAIN=$(az containerapp env show \
  --name "$ENV" \
  --resource-group "$RG" \
  --query "properties.defaultDomain" -o tsv)

PG_FQDN="${PG_APP}.internal.${ENV_DOMAIN}"
DATABASE_URL="postgres://postgres:${PG_PASSWORD}@${PG_FQDN}:5432/url_shortener"

# ── Postgres container ────────────────────────────────────────────────────────
az containerapp create \
  --name "$PG_APP" \
  --resource-group "$RG" \
  --environment "$ENV" \
  --image postgres:16 \
  --target-port 5432 \
  --ingress internal \
  --min-replicas 1 \
  --max-replicas 1 \
  --env-vars \
    POSTGRES_PASSWORD="$PG_PASSWORD" \
    POSTGRES_DB=url_shortener

echo "Waiting 20s for Postgres to be ready..."
sleep 20

# ── Run migrations via a one-shot job ─────────────────────────────────────────
ACR_SERVER="${ACR}.azurecr.io"

az containerapp job create \
  --name migrate-job \
  --resource-group "$RG" \
  --environment "$ENV" \
  --image "${ACR_SERVER}/url-shortener:latest" \
  --replica-timeout 120 \
  --trigger-type Manual \
  --registry-server "$ACR_SERVER" \
  --env-vars DATABASE_URL="$DATABASE_URL"

az containerapp job start \
  --name migrate-job \
  --resource-group "$RG"

echo "Waiting for migration job to complete..."
az containerapp job execution list \
  --name migrate-job \
  --resource-group "$RG" \
  --query "[0].properties.status" -o tsv

# ── Deploy app ────────────────────────────────────────────────────────────────
az containerapp create \
  --name "$APP" \
  --resource-group "$RG" \
  --environment "$ENV" \
  --image "${ACR_SERVER}/url-shortener:latest" \
  --target-port 3000 \
  --ingress external \
  --min-replicas 1 \
  --registry-server "$ACR_SERVER" \
  --env-vars DATABASE_URL="$DATABASE_URL"

APP_URL=$(az containerapp show \
  --name "$APP" \
  --resource-group "$RG" \
  --query "properties.configuration.ingress.fqdn" -o tsv)

# Update BASE_URL so generated short URLs use the public Azure hostname
az containerapp update \
  --name "$APP" \
  --resource-group "$RG" \
  --set-env-vars BASE_URL="https://${APP_URL}"

echo ""
echo "Deployed! App URL: https://${APP_URL}"
echo "Test: curl -X POST https://${APP_URL}/shorten -H 'Content-Type: application/json' -d '{\"url\":\"https://example.com\"}'"
