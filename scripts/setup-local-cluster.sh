#!/usr/bin/env bash
# One-time setup of the local Docker Desktop Kubernetes cluster for perampa development.
#
# Docker Desktop has neither cert-manager nor an ingress controller, so this script:
#   1. installs cert-manager and Traefik with Helm,
#   2. creates a self-signed root CA and a ClusterIssuer named "root-ca" (the chart's default issuer),
#   3. exports the CA certificate to .local/ca/ (git-ignored),
#   4. trusts it system-wide (macOS: automatic, asks for sudo; Linux: instructions are printed).
#
# Idempotent: safe to run again (upgrades the releases, keeps the CA, re-exports and re-trusts only when needed).
# Usage: scripts/setup-local-cluster.sh [--no-trust]
set -euo pipefail

KUBE_CONTEXT="docker-desktop"
CERT_MANAGER_VERSION="v1.22.0"
TRAEFIK_CHART_VERSION="43.3.1"
CA_COMMON_NAME="perampa dev root CA"
CA_DIR="$(cd "$(dirname "$0")/.." && pwd)/.local/ca"
CA_FILE="$CA_DIR/perampa-dev-root-ca.crt"
TRUST=true

for arg in "$@"; do
  case "$arg" in
    --no-trust) TRUST=false ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) echo "unknown argument: $arg" >&2; exit 1 ;;
  esac
done

for tool in kubectl helm openssl; do
  command -v "$tool" >/dev/null 2>&1 || { echo "$tool is required" >&2; exit 1; }
done

if [ "$(kubectl config current-context)" != "$KUBE_CONTEXT" ]; then
  echo "Current kubectl context is '$(kubectl config current-context)', expected '$KUBE_CONTEXT'." >&2
  echo "Enable Kubernetes in Docker Desktop and run: kubectl config use-context $KUBE_CONTEXT" >&2
  exit 1
fi
KUBECTL="kubectl --context $KUBE_CONTEXT"
HELM="helm --kube-context $KUBE_CONTEXT"

echo "==> Helm repositories"
helm repo add jetstack https://charts.jetstack.io --force-update >/dev/null
helm repo add traefik https://traefik.github.io/charts --force-update >/dev/null
helm repo update >/dev/null

echo "==> cert-manager $CERT_MANAGER_VERSION"
$HELM upgrade --install cert-manager jetstack/cert-manager \
  --namespace cert-manager --create-namespace \
  --version "$CERT_MANAGER_VERSION" \
  --set crds.enabled=true \
  --wait --timeout 5m

echo "==> Traefik chart $TRAEFIK_CHART_VERSION"
# Service type LoadBalancer: Docker Desktop publishes it on localhost:80 and localhost:443.
# HTTP is redirected to HTTPS for every Ingress. The IngressClass is named "traefik" (the chart's ingressClassName).
$HELM upgrade --install traefik traefik/traefik \
  --namespace traefik --create-namespace \
  --version "$TRAEFIK_CHART_VERSION" \
  --set ingressClass.name=traefik \
  --set ports.web.http.redirections.entryPoint.to=websecure \
  --set ports.web.http.redirections.entryPoint.scheme=https \
  --set ports.web.http.redirections.entryPoint.permanent=true \
  --wait --timeout 5m

echo "==> Self-signed root CA and ClusterIssuer 'root-ca'"
apply_issuers() {
  $KUBECTL apply -f - <<EOF
apiVersion: cert-manager.io/v1
kind: ClusterIssuer
metadata:
  name: perampa-selfsigned
spec:
  selfSigned: {}
---
apiVersion: cert-manager.io/v1
kind: Certificate
metadata:
  name: perampa-root-ca
  namespace: cert-manager
spec:
  isCA: true
  commonName: "$CA_COMMON_NAME"
  subject:
    organizations: ["perampa dev"]
  secretName: perampa-root-ca
  duration: 87600h
  privateKey:
    algorithm: ECDSA
    size: 256
  issuerRef:
    name: perampa-selfsigned
    kind: ClusterIssuer
---
apiVersion: cert-manager.io/v1
kind: ClusterIssuer
metadata:
  name: root-ca
spec:
  ca:
    secretName: perampa-root-ca
EOF
}
# The cert-manager webhook may need a few seconds after the Helm release is ready.
for attempt in 1 2 3 4 5 6; do
  if apply_issuers; then break; fi
  [ "$attempt" = 6 ] && { echo "could not create the issuers" >&2; exit 1; }
  echo "webhook not ready yet, retrying in 10 s"
  sleep 10
done
$KUBECTL wait --namespace cert-manager --for=condition=Ready certificate/perampa-root-ca --timeout=120s
$KUBECTL wait --for=condition=Ready clusterissuer/root-ca --timeout=120s

echo "==> Exporting the CA certificate to $CA_FILE"
mkdir -p "$CA_DIR"
$KUBECTL get secret perampa-root-ca --namespace cert-manager -o jsonpath='{.data.tls\.crt}' | base64 -d > "$CA_FILE"
chmod 644 "$CA_FILE"
FINGERPRINT="$(openssl x509 -in "$CA_FILE" -noout -fingerprint -sha1 | cut -d= -f2 | tr -d ':')"
echo "    SHA-1 fingerprint: $FINGERPRINT"

if [ "$TRUST" = false ]; then
  echo "==> Skipping trust (--no-trust). Trust $CA_FILE yourself to avoid browser warnings."
elif [ "$(uname -s)" = "Darwin" ]; then
  KEYCHAIN=/Library/Keychains/System.keychain
  if security find-certificate -a -Z -c "$CA_COMMON_NAME" "$KEYCHAIN" 2>/dev/null | grep -qi "$FINGERPRINT"; then
    echo "==> The CA is already trusted in the System keychain."
  else
    echo "==> Trusting the CA system-wide (macOS, sudo required)"
    sudo security add-trusted-cert -d -r trustRoot -k "$KEYCHAIN" "$CA_FILE"
  fi
else
  cat <<EOF
==> Trust the CA yourself (Linux):
    Debian/Ubuntu:  sudo cp "$CA_FILE" /usr/local/share/ca-certificates/perampa-dev-root-ca.crt && sudo update-ca-certificates
    Fedora/RHEL:    sudo cp "$CA_FILE" /etc/pki/ca-trust/source/anchors/ && sudo update-ca-trust
    Firefox and Chromium keep their own store: import the file under Settings > Certificates > Authorities.
EOF
fi

cat <<EOF

Done. Local cluster is ready:
  - ingress controller: Traefik (localhost:80 / localhost:443), IngressClass "traefik"
  - cert-manager with ClusterIssuer "root-ca" (the default of chart/values.yaml)
  - dev CA certificate: $CA_FILE (git-ignored)

Next: 'tilt up' at the repository root.
App URL: https://perampa-local.alin.qoffice.ro
EOF
