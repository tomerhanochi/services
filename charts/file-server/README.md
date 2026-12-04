# File Server Helm Chart

This chart deploys the Laravel for Rust file browser on port 8080. It expects an existing PostgreSQL database and one existing PersistentVolumeClaim for the local file tree. The application runs as uid/gid 65532 with a read-only root filesystem; the files PVC is mounted at `/var/lib/file-server/files` by default.

## Secrets

Create three Kubernetes Secrets before installing the chart. Keep secret values out of Helm values files.

```sh
kubectl create secret generic file-server-database \
  --from-literal=url='postgres://USER:PASSWORD@HOST:5432/DATABASE'
kubectl create secret generic file-server-app \
  --from-literal=app-key='base64:GENERATE_A_STABLE_LARAVEL_KEY'
kubectl create secret generic file-server-oauth \
  --from-literal=client-secret='OIDC_CLIENT_SECRET'
```

Generate the `APP_KEY` once with `/usr/local/bin/app key:generate --show` from the image (or `cargo run --bin file-server -- key:generate --show` in the workspace), then retain it across upgrades; changing it invalidates encrypted application data. Use a PostgreSQL role/database with permission to run the Laravel migrations. The app uses PostgreSQL-backed session and cache stores.

## Values

Set `fileServer.publicUrl`, OIDC issuer/client and endpoint URLs, secret references, and an existing files PVC. The redirect URI is derived as `<publicUrl>/auth/oidc/callback`; register this exact URI with the OIDC provider. Authorization and token URLs must use HTTPS. The provider must return `iss`, `sub`, `aud`, and `exp` claims in its ID token.

```yaml
fileServer:
  publicUrl: https://files.example.com
  databaseSecretKeyRef:
    name: file-server-database
    key: url
  appKeySecretKeyRef:
    name: file-server-app
    key: app-key
  oidc:
    issuer: https://identity.example.com/
    clientId: file-server
    authorizationUrl: https://identity.example.com/oauth2/authorize
    tokenUrl: https://identity.example.com/oauth2/token
    secretKeyRef:
      name: file-server-oauth
      key: client-secret
  files:
    root: /var/lib/file-server/files
    persistentVolumeClaimName: files-pvc
```

The chart does not create PostgreSQL, Secrets, or the files PVC. A Helm pre-install/pre-upgrade Job runs the Laravel migrations using the configured database and app-key Secrets; Helm waits for it to succeed before installing or upgrading the app. It has one local file root and one replica by default; use a shared volume with appropriate locking semantics before scaling replicas. Liveness/readiness use Laravel's `/healthz` route. Terminate public TLS at an ingress or Gateway and configure `APP_URL` to the public HTTPS origin.

An optional Gateway API HTTPRoute can be enabled with:

```yaml
httpRoute:
  enabled: true
  parentRefs:
    - name: public-gateway
      namespace: gateway-system
  hostnames:
    - files.example.com
```

Install after publishing a chart version:

```sh
helm install files oci://ghcr.io/OWNER/services/charts/file-server \
  --version CHART_VERSION --namespace files --create-namespace
```
