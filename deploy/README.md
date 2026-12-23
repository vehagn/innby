# Deploying Innby in the homelab

This is how `vehagn/homelab` installs [the chart](../charts/innby/README.md): one
directory per app under `k8s/apps/<group>/`, picked up by that group's Argo CD
ApplicationSet, which renders it with `kustomize build --enable-helm`. The chart comes
from `oci://ghcr.io/vehagn/charts` with [`values.yaml`](values.yaml); beside it are the
namespace, the sealed Secret, and the CloudNativePG cluster
([`cnpg-db.yaml`](cnpg-db.yaml)) that the chart uses by name.

| Workload | Kind | Reachable from |
|---|---|---|
| `innby-web` (`serve`, runs `migrate` first) | Deployment, 2 replicas | `fest.stonegarden.dev` on the external and internal gateways |
| `innby-admin` (`admin`) | Deployment | `fest-admin.stonegarden.dev` on the internal gateway only |
| `innby-mailer` (`mailer`) | Deployment | nothing; may only reach Postgres and `smtp.mailersend.net:587` |
| `innby-janitor` (`janitor`) | CronJob, hourly | nothing; may only reach Postgres |
| `innby-postgres` | CloudNativePG `Cluster`, 1 instance, 1 Gi | the Innby pods and the CNPG operator |

The chart gives each a Cilium network policy, Postgres's included; the workloads' can
name MailerSend and Authelia by hostname.

## Steps

1. **Release.** `just release <version>` tags a release, and CI publishes the image as
   `ghcr.io/vehagn/innby:v<version>` and the chart as
   `oci://ghcr.io/vehagn/charts/innby:<version>`. New GHCR packages are private: make
   both public, or give Argo CD credentials. Set `version` in `kustomization.yaml` to
   that release.
2. **Values.** Edit `values.yaml`: your name and contact address for the privacy notice,
   and the sender address. Events are made in the admin UI once it runs. For single
   sign-on, uncomment `oidc`, and register the client in Authelia as
   [docs/single-sign-on.md](../docs/single-sign-on.md) shows. The admin's network policy lets it reach
   `authelia.stonegarden.dev`.
3. **Secrets.** `cp secrets.example.env secrets.env` and fill it in: the link key, the
   admin password hash (`just innby hash-password`; leave it out to log in only through
   Authelia) and JWT secret, the OIDC client secret if you use single sign-on, and the
   SMTP credentials from step 4. Then from the repository root run `just seal`
   (in the dev container it needs your kubeconfig: open that with `INNBY_DEV_KUBE=1 just
   dev`) and uncomment `sealed-secrets.yaml` in `kustomization.yaml`. `secrets.env` is gitignored;
   never commit it.
4. **MailerSend.** Verify the sender domain (SPF, DKIM, DMARC), accept the DPA, and
   create SMTP credentials for step 3. In the domain's settings, turn off tracking of
   opens and clicks: opens are told by a picture in the mail, and clicks by sending each
   link, the guest's own among them, by way of MailerSend. SMTP has no way to say so per
   mail, so check it's still off now and then.
5. **Argo CD.** Copy this directory (without `secrets.env`) to
   `k8s/apps/<group>/innby` in `vehagn/homelab`, and add `innby` to that group's
   `AppProject` destinations.
6. **Check.** `https://fest.stonegarden.dev/readyz` should answer 200. Create an event
   and a test invitation in the admin UI, open its link, answer, then delete it from the
   RSVP page. Prometheus's page of alerts should list `InnbyDataOverdueForDeletion`.

To see what Argo CD will apply, `helm template innby charts/innby --namespace innby
--values deploy/values.yaml` from the repository root renders the chart's part. Argo CD
also tells the chart what the cluster has, which adds the ServiceMonitor and the alert:
`--api-versions monitoring.coreos.com/v1/ServiceMonitor --api-versions
monitoring.coreos.com/v1/PrometheusRule` does the same.

## Things to verify after the first deploy

- **Client addresses.** Group sign-up, `/lost` and admin logins are rate-limited per
  client address, taken from the `X-Forwarded-For` entry the gateway appends. If the external gateway
  SNATs traffic so that every request seems to come from a node, the limit becomes
  shared by everyone. `whoami-dev.stonegarden.dev` shows what the gateway forwards.
- **Network policies.** No other app in the cluster uses Cilium network policies yet. If
  something can't connect, `hubble observe --namespace innby --verdict DROPPED` shows
  what was blocked.
- **Logs.** A guest's link is in the path of each request they make. Innby never logs it;
  see that the gateways' access logs and Hubble don't either, and that no log is kept
  past the 30 days after the event.
- **Backups.** The cluster has no backup configured, on purpose: nothing here should
  outlive the 30 days after the event. If you add one, keep its retention within that.
