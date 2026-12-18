# -*- mode: Python -*-
# Local dev loop for perampa on the Docker Desktop Kubernetes cluster. No registry is needed: Docker Desktop's
# Kubernetes uses the same Docker daemon Tilt builds with, so images are visible to pods directly.
# One-time cluster setup (cert-manager, Traefik, root-ca issuer): scripts/setup-local-cluster.sh

allow_k8s_contexts('docker-desktop')

NAMESPACE = 'perampa-local'
HOST = 'perampa-local.alin.qoffice.ro'

helm_values = ['chart/values-local.yaml'] if os.path.exists('chart/values-local.yaml') else []
values_args = ' '.join(['-f ' + v for v in helm_values])

# Dev-only overrides:
#  - relaxed rate limits (the Vite watch build and the landing page make many requests),
#  - a writable root filesystem (cargo watch writes build output into the container),
#  - a long startup probe: the first cargo build inside the container takes several minutes,
dev_set = ' '.join([
    '--set rateLimit.app.average=1000 --set rateLimit.app.burst=2000',
    '--set rateLimit.general.average=1000 --set rateLimit.general.burst=2000',
])
app_dev_set = ' '.join([
    '--set app.readOnlyRootFilesystem=false',
    '--set app.startupProbe.periodSeconds=5 --set app.startupProbe.failureThreshold=360',
    "--set-string 'app.logLevel=info\\,perampa=debug'",
])

# Chart dependencies (Groundhog2k postgres). Repositories are derived from Chart.yaml so a new dependency never needs
# a manual helm repo add. Runs at load time because the helm template calls below need the dependencies.
local(
    "grep -E '^\\s+repository:' chart/Chart.yaml | awk '{print $2}' | sort -u | while read -r url; do " +
    "helm repo add \"$(echo \"$url\" | sed -E 's#https?://##; s#[^A-Za-z0-9]+#-#g; s#-$##')\" \"$url\" --force-update >/dev/null; done && " +
    'helm dependency build chart',
    quiet=True,
)

# --- Infra: Postgres, Rauthy (+ Mailpit sidecar), secrets, ingresses, rate limits ----------------------------------
# Installed with helm upgrade --wait instead of tilt's helm(): the chart generates its secrets with lookup (which
# helm template cannot do) and they must survive re-renders.
local_resource(
    'chart',
    cmd=('helm upgrade -i --wait --timeout 10m --set app.enabled=false %s ' % dev_set +
         '--create-namespace -n %s %s perampa chart' % (NAMESPACE, values_args)),
    deps=['chart/Chart.yaml', 'chart/Chart.lock', 'chart/values.yaml', 'chart/templates'] + helm_values,
    labels=['infra'],
    links=[link('https://%s/auth/v1/' % HOST, 'Rauthy (admin UI)')],
)

# --- App (Rust server + landing page) -------------------------------------------------------------------------------
# Dev image: cargo watch + vite build --watch (Dockerfile.dev). Source edits are synced, no rebuild.
docker_build(
    'perampa', '.', dockerfile='Dockerfile.dev',
    ignore=['chart', 'docs', 'scripts/setup-local-cluster.sh', 'target', '**/node_modules', 'landing/dist', '.local'],
    live_update=[
        fall_back_on([
            'Cargo.toml', 'Cargo.lock',
            'landing/package.json', 'landing/package-lock.json',
            'landing/vite.config.ts', 'landing/tsconfig.json',
        ]),
        sync('src', '/app/src'),
        sync('migrations', '/app/migrations'),
        sync('landing/src', '/app/landing/src'),
        sync('landing/public', '/app/landing/public'),
        sync('landing/index.html', '/app/landing/index.html'),
    ],
)
# Re-render the app manifests when the chart changes.
watch_file('chart/templates')
watch_file('chart/values.yaml')
k8s_yaml(local(
    'helm template perampa chart -n %s %s ' % (NAMESPACE, values_args) +
    '--show-only templates/app-deployment.yaml --show-only templates/app-service.yaml ' +
    '%s %s' % (dev_set, app_dev_set),
    quiet=True,
))
k8s_resource(
    'perampa', resource_deps=['chart'], labels=['apps'],
    links=[link('https://%s' % HOST, 'Landing page'), link('https://%s/llms.txt' % HOST, 'llms.txt')],
)
