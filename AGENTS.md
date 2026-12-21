# AGENTS.md

Guidance for AI coding agents working on this repository (Claude Code and others). `CLAUDE.md` just imports this file.

## Documentation rules

- Keep this file and `README.md` up to date in the same change that introduces a decision or a technically important detail.
- `README.md` is for humans (users, developers, operators). `AGENTS.md` is for agents: conventions, gotchas, architecture, rules.
- All code, comments, documentation, and commit messages are written in English (the maintainer talks to agents in Romanian; that never leaks into the repo).
- Never commit or push unless explicitly asked.
- Be careful with `.gitignore`: never commit secrets, kubeconfigs, private keys, local values files, or the exported dev CA certificate.
- License: MIT (`LICENSE` file at the root).

## Ways of working

- Do not run long-running things on the local machine: no Docker builds, no browser testing (Chrome or any other), no Tilt or cluster operations. The maintainer builds, runs and tests those personally. Say what should be checked and let them do it.
- Quick, local checks are fine (formatting, type checks, fast unit tests, reading files). Running unit tests locally is explicitly allowed.

## What perampa is

- An MCP server for owners of car repair shops (Romania first). Fields and rules follow Romanian legislation and practice.
- Owners use the AI agent they already have: the Claude mobile app and website, ChatGPT, Gemini. All of them support custom connectors.
- It manages customers, cars and repair quotes ("devize").
- The name is written `perampa`, one word.

## Domain model

### Services and members

- **Service** (a repair business; never call it "organization").
  - A user can own or belong to many services.
  - The first one created is the default; the default can be changed.
  - If the user has several services and no default applies, ask which one: the command fails with the list of services and the agent asks the user in chat, then repeats it with `--service <id|name>` (no MCP elicitation: the server is stateless).
  - If the user has no service at all, the agent must be told so and propose creating one first.
  - No limit on how many services a user can create.
- **Roles:** the creator is the *owner*.
  - Other members have the same rights, except deleting the service and managing members.
  - Only the owner can list, add and remove members.
  - The owner adds members by email: no confirmation mail and no invitation status (no pending or accepted). The email is simply a member of the service.
  - Membership is keyed by email and resolved on every request: the server matches the email from the access token against the service members, so it works whenever that person signs in (nothing special happens at first login).
  - Only social login is enabled in Rauthy (Google and others verify emails themselves); still check that the token marks the email as verified.

### Service settings

- Legal name (SRL), CUI, J number and other Romanian legal identifiers.
- Contact data (phone, email). Customers have contact data too.
- Optional terms & conditions, printed in the PDF footer.
- VAT on/off. Default on, default rate 21% (current Romanian standard rate), editable.
- Currency (default RON).
- Document language (ro default, en supported). It drives the PDF labels; the agent always answers in the language of the user.
- Quote number prefix (default `DEV`) and start number. Default start is 1, so the first quote is `DEV 001` (the counter starts at 0). Both are overridable.
- Optional stamp image and optional logo (below).

### Stamp and logo

- **Stamp upload:**
  - The agent returns a short-lived link, valid 15 minutes. The user opens it on a phone (camera) or uploads a file.
  - Upload limit: 16 MB (before resizing).
  - The image is resized very small anyway: at most 480 px on the longest side, which prints about 4 cm wide at 300 dpi on an A4 quote. It is stored in the database as a Base64 PNG.
  - Background removal: near-white pixels become transparent during the resize. This works for stamps photographed or scanned on white paper, and is not perfect on coloured backgrounds or shadows.
  - Storage: a separate table (for example `service_stamps`), one-to-one with services (primary key and foreign key to the service id; deletes are soft like everywhere else), never a column of the services table, so normal service queries never load the image bytes.
  - It appears in the quote PDF footer.
- **Logo:** optional, appears small in the top-left corner of the quote PDF header.
  - Exactly the same mechanism and size as the stamp (480 px max on the longest side): short-lived upload link (15 minutes), camera or file upload (one or the other), 16 MB limit, resized very small, near-white background made transparent.
  - Stored as a Base64 PNG in its own one-to-one table (for example `service_logos`), encrypted, soft-deleted.
  - Without a logo the header has only the company name and legal data.

### Customers and cars

- **Customers:**
  - Individuals: name, contact, optional CNP (stored encrypted, never verified, never a search key).
  - Companies: company name, CUI, registration number, address, contact.
  - CUI is unique per service.
  - Fields follow Romanian legislation. Soft delete only.
- **Cars:**
  - Belong to a customer (one customer, many cars).
  - VIN and registration plate are required, plus make, model and year of manufacture. No free-text details field on cars.
  - The plate and the VIN are each unique per customer: a customer cannot have two cars with the same plate or the same VIN, but different customers may (for example after a sale).
  - Soft-deleted cars do not block reusing a plate or a VIN.

### Quotes (devize)

- Belong to a customer and a car.
- Odometer reading at issue time: required, never empty, a whole number of kilometers (no miles). Stored only on the quote, never as a "last known mileage" on the car.
- Lines are parts or labour, each with a unit of measure (pieces, hours, litres, grams, ...), quantity, unit price, and an optional discount.
  - Quantities may have decimals (for example 1.5 litres), though most are whole numbers.
  - Use exact decimal types, never floats, for quantities and money.
  - Discounts apply per line and on the total, each as a percentage or a fixed amount.
- **Prices are stored without VAT.** VAT and the gross total are computed on the total and shown separately.
- No statuses. Editable at any time.
- Optional free-text field `notes` ("observații" in Romanian: findings, recommendations), printed on the PDF when present.
- Tracks creator, last modifier and timestamps.
- Numbered automatically: `<prefix> <number>` (for example `DEV 001`). Numbers are never reused, even after a quote is deleted. The counter is per service.
- Invoices are out of scope (other MCP servers such as SmartBill handle them).
- No command to duplicate a quote.

### Line item catalog

- Optional, per service. Remembers items already used (name, unit, default price, type).
- Quote lines copy values from the catalog, they never reference it, so catalog changes never alter old quotes.
- Free-text lines always work.
- Search covers only previously used items.

### PDF and links

- **PDF:** generated on the fly with Typst (library, no browser).
  - A4 portrait, a single format with no options.
  - Keep the template very light, load fonts once at startup.
  - File name: `<quote name>_<customer name>_<plate>_<date>.pdf`.
- **Links:** every temporary link is a 10-character opaque code (Crockford base32, lowercase, no look-alike characters; lookup forgives case, `i`/`l`/`o` and dashes) stored in the `short_links` table (`code`, `kind` = `pdf|share|stamp|logo`, `ref_id`, `expires_at`). Short on purpose: agents copy them to the user letter by letter and long HMAC tokens got mangled. Expired rows are purged opportunistically on link creation (hard delete is fine there: it is not business data). Links are still not revocable by any command (the operator can delete the row). `src/links.rs` owns creation, resolution and the validity parser.
  - Owner download link: valid 15 minutes.
  - Customer share link: valid 30 days by default; `quotes share --days N` and/or `--hours N` override it (1 hour to 365 days; the agent passes them when the user asks for another duration). Points to a frozen snapshot copy of the quote (the original stays editable) and serves the PDF directly.
  - The share link keeps working until it expires even if the original quote, or the whole service, is later deleted (the snapshot is an independent copy).

## MCP design

- Rust, `rmcp` (official SDK) on `axum`, streamable HTTP transport. Always target the latest MCP protocol version (verify what `rmcp` supports when implementing) and use elicitation where possible.
- Only two tools, to keep the agent context small: `read_instructions` and `execute`.
  - `execute` takes fake-CLI commands (for example read quotes, search, download quote as PDF; also listing users of a service, customers, cars of a customer).
  - The server-level instructions tell the agent to call `read_instructions` first.
  - `read_instructions` returns hand-written notes followed by the full fake-CLI help text (every command, argument and option), generated from a single command catalog that also drives `execute` and its `help` command. It must state that prices are without VAT and what to do when the user has no service.
  - Pattern reference: the `fc` CLI in `alinflorin/frederic-coultier` (`src-tauri/src/agent/cli/`).
- Everything the server returns to the agent is in English: instructions, command reference, results, errors, field names. Translating for the user is the agent's job. The only localized output is the quote PDF, whose labels follow the service language setting.
- Results label money clearly: net prices, VAT and gross total separately.
- Every list command supports filtering, sorting, search and pagination.
- Search ignores case and diacritics, so "stefan" finds "Ștefan" (for example with the PostgreSQL `unaccent` extension and case-insensitive matching).
- Roadmap (not in v1): external parts catalogs, service procedures lookup.

### How a session works

The user adds perampa as a custom connector in Claude, ChatGPT or Gemini and signs in through Rauthy. The agent calls `read_instructions`, then drives everything through `execute`. List commands return JSON; the agent renders tables. PDFs come back as a temporary signed link.

## Landing page UI

### Content

- Very simple. It shows the central MCP URL (the environment base URL), which users paste into their agent as a custom connector.
- Tabs, one per agent: Gemini, ChatGPT, Claude and Muse (Meta's new assistant). Each tab has short steps.
  - Gemini, ChatGPT and Claude: add it manually in the plugins/connectors section and paste the MCP URL.
  - Muse: according to the maintainer you can give the link directly to Muse and it creates the connector by itself (verify before publishing the text).
- A ready-made prompt for agents that can install their own connector. The user pastes it into the agent; it contains the MCP URL and tells the agent to add perampa as a custom MCP connector (for example: "Add this MCP server as a connector: <URL>"). Generated from the environment base URL.
- A short message suggesting that users add a line to their agent's system prompt or custom instructions (or their app's equivalent), so the agent reaches for perampa on its own. Suggested text: "For everything related to my car repair service (customers, cars, quotes), use the perampa connector."
- A link to `/llms.txt` (a small link in the page, plus `<link rel="alternate">` in the head).
  - `/llms.txt` is a plain-text file in English, served by the Rust server next to the landing page (public, no auth, generated or built with the environment base URL).
  - It says what perampa is, gives the MCP URL, and explains how to connect it to an agent, so AI agents reading the site can set it up.
- Footer with links to two separate pages: Terms of Service (`/terms`) and Privacy Policy (`/privacy`). Prerendered and translated (ro/en) like the landing page, same theme. Draft the texts for the maintainer to review; do not present them as legal advice.
- Copy buttons everywhere, no exceptions: the MCP URL, the agent-install prompt, the system-prompt suggestion, any URL or snippet shown in the tabs, and the `/llms.txt` link (copy its full URL). Click feedback, accessible.
- No analytics or tracking for now. Nothing else on the page.

### Look and behavior

- Scrolling narrative page, mobile first (not a one-viewport one-pager any more): hero (catchphrase "AI la tine în service", one button, self-playing phone demo), three feature cards, "How to start" (copy the address, then the per-assistant tabs), a collapsible advanced block (install prompt and system-prompt line), three trust points, a closing call to action. Plain language for mechanics: say "address" and "assistant", never MCP, URL, connector or agent in visible text (menu names of third-party apps stay as they are). From `lg` the phone has a fixed size (explicit height and width) so growing chat content never moves the layout.
- Fully responsive and very good on mobile; on small screens it may scroll.
- Must look extraordinarily good: simple in content, polished in design (strong typography, spacing, a coherent custom theme, tasteful motion that respects reduced-motion, great in light and dark).
- When building it, use the frontend-design skill if available. Do not open it in a browser yourself; the maintainer checks the result visually at mobile and desktop widths.
- Top bar with a theme selector: auto, dark, light. Default auto (follows the system).
- Multilanguage with react-i18next: Romanian and English. Default Romanian, with language detection from the browser. All text is translated. Translation files are JSON files in the `public/` folder (for example `public/locales/ro/translation.json`, same layout as `frederic-coultier`).
- shadcn/ui with a custom theme, light and dark variants.
- Generate the SVG logo and use it as favicon too. Prerender at build time for SEO.

## Architecture and stack

- One Rust project at the repository root. `GET /` with `Accept: text/html` serves the landing page; everything else behaves as a normal MCP/OAuth resource server (401 with auth discovery metadata when unauthenticated).
- `landing/`: Vite, React, TypeScript, React Compiler, shadcn/ui with a custom theme, SVG logo generated by the agent (also the favicon). Prerendered at build time inside the Docker build (SEO), served by the Rust binary; no Node at runtime. Dev image: `Dockerfile.dev` per service for Tilt live updates.
- Auth: [Rauthy](https://github.com/sebadob/rauthy) (OIDC) with CIMD and DCR enabled. Google, Facebook and others are delegated later (not now). perampa validates its tokens and publishes OAuth protected-resource metadata. Rauthy needs SMTP to start, so run a Mailpit sidecar next to it.
- One host per environment for everything: Rauthy under the `/auth` prefix (issuer includes the path, keep discovery metadata consistent), the rest goes to the Rust server. A single Ingress (Traefik).
- Database: PostgreSQL via the `postgres` chart from the Groundhog2k Helm repository, one instance with two databases (app and Rauthy). Access with `sqlx`; migrations are embedded in the binary and run at startup.
- Observability: structured JSON logs on stdout and a health endpoint for Kubernetes.

## Repository layout

- `/` Rust MCP server (`Cargo.toml`, `src/`, `migrations/`, `Dockerfile`, `Dockerfile.dev`, `Tiltfile`)
  - `src/main.rs` startup (config, DB, migrations, router); `app.rs` shared state; `config.rs` env vars; `util.rs` helpers.
  - `src/mcp.rs` the two MCP tools; `src/auth.rs` token validation middleware; `src/web.rs` plain HTTP routes (landing, health, `/llms.txt`, OAuth discovery, uploads, PDF downloads).
  - `src/crypto.rs` AES-256-GCM; `src/links.rs` short temporary links; `src/money.rs` exact decimal totals; `src/images.rs` stamp/logo processing; `src/pdf.rs` quote document model and Typst rendering.
  - `src/cli/` the fake CLI: `catalog.rs` (single source of truth for commands, options and help), `parse.rs`, `handlers.rs` (one function per command), `query.rs` (generic list/search/sort/paging), `quotes.rs` (quote loading, line parsing, snapshots).
- `chart/` Helm chart (`values.yaml`, `values-stg.yaml`, `values-prd.yaml`); PVC sizes configurable from values
- `landing/` landing page
- `scripts/` helper scripts, including the local cluster setup
- `.github/workflows/` CI/CD

## Environments and deployment

| Env | Namespace | URL |
| --- | --- | --- |
| stg | `perampa-stg` | `perampa-stg.alin.qoffice.ro` |
| prd | `perampa` | `perampa.alin.qoffice.ro` |

- Both run on the same k3s cluster (the Ingress controller there is Traefik).
- GitHub environments `stg` and `prd` each hold a `KUBECONFIG` secret; `prd` has no approval gate (tags deploy automatically).
- A real `perampa.ro` domain may come later.
- Most secrets (database credentials, signing keys, ...) are generated by Helm on first install; do not add them to GitHub.

## CI/CD (GitHub Actions)

- Push to `main`: build (no tests, they run on pull requests only), push the image and the chart, deploy to `stg` automatically. The version is the commit SHA (image tag = SHA, chart version `0.0.0-sha-<SHA>`, appVersion = SHA).
- Push of a semver tag without a `v` prefix (`1.2.3`, `1.2.3-rc.1`): build (no tests), push the image and the chart, deploy to `prd` automatically, then create the GitHub release (with generated notes) if it does not exist yet. Image tag, chart version and chart appVersion are all identical to the git tag. The `prd` GitHub environment must have no required reviewers (an approval gate would block later runs). Tag only commits that already ran on `stg`.
- Pull requests to `main`: the workflow runs (build and the unit tests) but never pushes images. This is the only place the tests run in CI, so changes should go through a PR.
- Image build: a reusable workflow builds natively on amd64 and arm64 in parallel, pushes by digest and merges a multi-arch manifest on GHCR. Cache is `type=gha`, scoped per platform; pushing from `main` is what feeds it.
- Unit tests run inside the Docker build on pull requests (a dedicated test stage, enabled by the build arg `RUN_TESTS`, default `true`; CI passes `false` on pushes to `main` and tags; the JUnit report is exported and shown on the run, and failing tests fail the image).
- Deploy: `helm upgrade -i --wait --atomic` of the chart (published as an OCI artifact on GHCR) into the environment namespace, with `chart/values-<env>.yaml`, using the `KUBECONFIG` secret of the GitHub environment (`stg`, `prd`). Only one deploy per environment at a time.
- **Social login (upstream providers):** Rauthy 0.38.4 cannot take upstream providers from its config file (the maintainer declined a bootstrap file, issue #1912), so `chart/templates/rauthy-social-providers-job.yaml` (Helm post-install/upgrade hook, rendered only when some provider under `rauthy.socialProviders` has credentials; Google, Facebook (generic OIDC against Meta's endpoints, unverified), Microsoft (generic OIDC against the Entra ID `common` endpoints; `auto_link` stays on at the maintainer's request, although the Entra email claim is not guaranteed verified, which is an accepted takeover risk), GitHub (Rauthy type `github`, plain OAuth2, scope `read:user user:email`, endpoints unverified against a live Rauthy) and "Sign in with Claude", the latter a generic OIDC provider; all use `auto_link`, so a login whose email matches an existing account is linked to it) reconciles the providers through the API: per provider it creates it when missing, updates it when it differs from the chart values, and does nothing otherwise. Providers are matched by name; others are never touched. To add a provider, follow the comment at the top of the template (values, Secret, Job env, one `reconcile` call). It authenticates with a bootstrap API key (group `AuthProviders`, secret generated in `perampa-secrets`) that Rauthy creates only on an empty database; on an older database the Job warns and exits 0. There is no "Sign in with ChatGPT" login: OpenAI offers it only to selected commercial partners, so ChatGPT is supported as an agent (connector) only. Use one OAuth client per provider and environment, each with the redirect URI `https://<host>/auth/v1/providers/callback`. Verified locally against Rauthy 0.38.4: the bootstrap API key (legacy `bootstrap.api_key`) works, `POST /providers` lists full configs including the client secret, `POST /providers/create` and `PUT /providers/{id}` take the body in the Job, and Rauthy stores the scope URL-encoded (`openid+profile+email`), which the Job normalizes before comparing. Gotcha: in busybox `sh` write the API key header through a variable (`"${D}${SECRET}"` with `D='$'`), because `"\$$SECRET"` silently drops the secret.
- Deploy-time secrets: `chart/values-<env>.yaml` may contain `"${NAME}"` placeholders (inside double quotes). The deploy workflow fills each one from the GitHub secret `NAME` (taken from `toJSON(secrets)`, so nothing is listed by hand) and fails if one is missing. Currently `RAUTHY_ADMIN_EMAIL`, `RAUTHY_ADMIN_PASSWORD`, `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` and `CLAUDE_CLIENT_ID`/`CLAUDE_CLIENT_SECRET` and `GH_CLIENT_ID`/`GH_CLIENT_SECRET` and `MICROSOFT_CLIENT_ID`/`MICROSOFT_CLIENT_SECRET` and `FACEBOOK_CLIENT_ID`/`FACEBOOK_CLIENT_SECRET`, set per GitHub environment (`stg`, `prd`). Locally the same values live in the git-ignored `chart/values-local.yaml`. Rauthy applies them only to an empty database.
- Always use the latest versions of actions. Split Cortex pins actions by commit SHA with the version in a comment; do the same and keep them current with Dependabot.
- Pattern reference: `alinflorin/splitcortex` (`.github/workflows/docker-service.yaml`, `deploy.yaml`, `Tiltfile`). Differences: main deploys to stg by commit SHA, tags deploy to prd.

## Helm chart

- Lives in `chart/`. Dependencies: PostgreSQL (Groundhog2k repository, `https://groundhog2k.github.io/helm-charts/`). Rauthy and the Mailpit sidecar are deployed by the chart. Ingress controller (Traefik) and cert-manager are provided by the cluster, not by the chart.
- One Postgres instance, two databases: the app and Rauthy.
- PVC sizes (Postgres and anything else persistent) are configurable from `values.yaml`.
- Secrets (database credentials, the signing key (currently unused since links became DB codes, still validated at startup), the field encryption key, Rauthy secrets) are generated by Helm on first install and must be kept across upgrades. Do not put them in GitHub.
- **Rule:** never set resource `limits` or `requests` in Kubernetes manifests or Helm charts (YAML files, templates, values, dependency overrides). Leave them out by default, but make them overridable: every workload in the chart exposes a `resources: {}` value (empty by default) that the template renders only when set, so an operator can add limits or requests from a values file without editing templates.
- **TLS and ingress class:** the Ingress carries the cert-manager annotation `cert-manager.io/cluster-issuer: <issuer>` and uses ingress class `traefik`. The issuer name is a value.
  - `values.yaml` (local dev) defaults it to the self-signed root CA ClusterIssuer created by the setup script (name: `root-ca`).
  - `values-stg.yaml` and `values-prd.yaml` both override it with `letsencrypt-prod`, the ClusterIssuer that already exists on the k3s cluster.
  - The chart does not create issuers or install cert-manager.
- **Rate limiting** uses Traefik: `Middleware` resources of kind `rateLimit` (`traefik.io/v1alpha1`) in the chart, attached to the Ingress with the annotation `traefik.ingress.kubernetes.io/router.middlewares: <namespace>-<middleware-name>@kubernetescrd`.
  - Limits (`average`, `period`, `burst`, trusted proxy depth `ipDepth`) are values, with a master `rateLimit.enabled` switch.
  - The MCP route is limited per token, not per IP, because calls come from the AI vendors' cloud servers whose IPs are shared by many users: `sourceCriterion.requestHeaderName: Authorization` (the bearer token; it changes on refresh, so treat it as per user session).
  - Requests without the header share one bucket, so keep a looser per-IP middleware on the landing page and `/auth` routes.
  - A stricter true per-user limit (by the token's subject) can be added inside the Rust server later.
  - Dev may raise the limits (the Vite dev server makes many requests).
  - Pattern: `chart/templates/rate-limits.yaml` in `alinflorin/splitcortex`.
- One Ingress per environment: `/auth` goes to Rauthy, everything else to the Rust server.

## Local development

- Tilt against the Docker Desktop Kubernetes cluster. No local registry: Docker Desktop's Kubernetes shares the Docker daemon Tilt builds with, so images are used directly (unlike k3s in Split Cortex). Each service has a `Dockerfile.dev` with live update.
- `scripts/` has a one-time local cluster setup script (Docker Desktop has neither cert-manager nor an ingress controller): install cert-manager and Traefik with Helm, create a self-signed root CA ClusterIssuer, export the CA certificate to a git-ignored folder and trust it system-wide.
- Local domain: `perampa-local.alin.qoffice.ro` (a public DNS record under `alin.qoffice.ro` that resolves to 127.0.0.1, so `/etc/hosts` stays untouched); the dev CA from the setup script issues its certificates.
- `chart/values.yaml` holds the defaults and is what local development (Tilt) uses, so its defaults must work for dev. `values-stg.yaml` and `values-prd.yaml` only override what differs per environment. An optional `chart/values-local.yaml` for personal tweaks and local secrets is git-ignored (Tilt passes it to Helm when it exists). Currently it sets `rauthy.admin.password` (the fixed initial Rauthy admin password; empty means generated by Helm; applies only when the Rauthy database is empty). Never put real secrets anywhere else.

## Implementation notes

- **Runtime configuration (env vars of the Rust binary):** `PERAMPA_BASE_URL`, `DATABASE_URL`, `OIDC_ISSUER` (Rauthy issuer, `https://<host>/auth/v1`), `SIGNING_KEY` (base64, 32+ bytes), `ENCRYPTION_KEY` (base64, exactly 32 bytes), `STATIC_DIR` (default `/app/static`), `PORT` (default 8080), `RUST_LOG`, and optional `OIDC_JWKS_URL` (in-cluster JWKS URL such as `http://rauthy:8080/auth/v1/oidc/certs`; locally a pod cannot reach its own public host or trust the dev CA, so keys and userinfo are fetched from there; the userinfo URL is derived from it).
- **Endpoints:** MCP streamable HTTP and `GET /` landing share the path `/` (the `Accept: text/html` check decides). Others: `/health` (checks the database), `/llms.txt`, `/.well-known/oauth-protected-resource`, `/upload/{token}`, `/d/{token}` (owner PDF, 15 min), `/s/{token}` (customer share PDF, 30 days), `/terms`, `/privacy` and assets from `STATIC_DIR`. The literal `%%BASE_URL%%` in served `.html` files is replaced by the base URL.
- **Adding a CLI command:** add an entry to `COMMANDS` in `src/cli/catalog.rs` (this also updates `help` and `read_instructions`), a match arm in `cli::handlers::dispatch`, and unit tests. Never hand-write help text elsewhere.
- **Tokens:** Rauthy issues JWTs; CIMD clients may get EdDSA tokens, DCR clients RS256, so validation accepts the algorithm named in the token header. If the access token has no `email` claim the userinfo endpoint is called (cached 5 minutes). The email must be verified.
- **Agent prompt policy:** act first, do not interrogate. `NOTES` in `src/cli/mod.rs` tells agents to run create/update commands with what the user gave, never to ask about optional fields or confirm empty ones, and to ask only when a command fails on a required field. Create results carry `not_set` (optional fields left empty) so the agent can mention them once afterwards. Only deletions need confirmation.
- **MCP is stateless** (`NeverSessionManager`, `legacy_session_mode(false)`, JSON responses): no `Mcp-Session-Id`, no in-memory sessions, so restarts and several replicas are fine. Reason: Gemini caches the session id and never re-initializes after the 404 a restart causes. Consequence: no elicitation, no server-to-client requests or notifications. The Host header allow-list is the host of `PERAMPA_BASE_URL`.
- **Status of verification:** the unit tests (`cargo test`, 56 at the time of writing) cover the pure logic: parsing, catalog and help, money, images, crypto and links, PDF rendering (real Typst compile), line parsing, URL and header helpers. The SQL in `src/cli/handlers.rs` and `query.rs` has never run against a real PostgreSQL (no local database by policy): the first run on the local cluster is the integration test. Unverified assumptions: the Rauthy configuration keys in the chart (written from the 0.38.4 reference config), the Muse/Gemini/ChatGPT/Claude connector menu names on the landing page, and `unaccent` being creatable by the application database role.
- **Crate API notes (versions at the time of writing):** `rmcp` 3.16 (`#[tool_router]`, `#[tool_handler]`, `ContentBlock`, `ServerConfig`), `typst` 0.15 with `typst-layout` for `PagedDocument` and `typst-kit` embedded fonts, `sqlx` 0.9 (dynamic SQL strings must be wrapped in `sqlx::AssertSqlSafe`; only interpolate fixed identifiers), `aes-gcm` 0.11, `hmac` 0.13, `jsonwebtoken` 12 (`rust_crypto` feature).
- **Landing page:** `landing/` builds with `npm ci && npm run build` into `landing/dist` (client build, SSR build, `scripts/prerender.mjs`); tests with `npm test` (Vitest + React Testing Library). `PhoneDemo.tsx` is the self-playing phone chat on the landing page (it shows only everyday use, no service setup or image uploads: creating a quote, PDF, customer link, listing quotes, and a phone-number lookup; script keys `SCRIPT`, texts under `demo` in the translations, decorative: `role="img"` with an aria-label, fully shown with `prefers-reduced-motion`); when the conversation ends a call-to-action sheet slides up inside the phone (MCP URL with copy button, "see the steps" link to `#install`, replay button) and the loop stops; the phone sits next to the hero text from `lg`. The client replaces the prerendered markup with `createRoot` (no hydration). Translations are JSON under `public/locales/{ro,en}/translation.json` and are also bundled by `src/i18n.ts` so first paint is translated. Theme and language are stored in `localStorage` (`perampa-theme`, `perampa-lang`). The Terms and Privacy texts are drafts. The legal name is the fixed string `perampa.alin.qoffice.ro` and the contact email is `contact@<window.location.hostname>`, both filled in at runtime by `LegalPage.tsx` from the `{{name}}` and `{{email}}` placeholders in the translations (the prerendered HTML uses the production host as fallback).
- **Rate limiting:** unauthenticated requests to `/` share one bucket of the per-token limiter (the landing page and MCP share the path); the default limits are generous. `ingress.publicPaths` in the chart must match the public routes of the server.
- **Local development:** run `scripts/setup-local-cluster.sh` once (cert-manager, Traefik, `root-ca` issuer, CA exported to `.local/ca/`; pass `--no-trust` to skip the macOS trust step), then `tilt up`. `scripts/mcp-inspector.sh` starts the MCP Inspector (web UI, needs Node 22.23+/24.22+/26.12+) preconfigured for `https://perampa-local.alin.qoffice.ro` (override with `PERAMPA_URL`); it writes a read-only config to the git-ignored `.local/mcp-inspector/mcp.json`, trusts the dev CA through `NODE_EXTRA_CA_CERTS`, and sign-in goes through OAuth discovery and dynamic client registration against the local Rauthy (nothing to configure by hand). Mailpit (Rauthy's mail) is on port 8025 of the Rauthy pod: `kubectl port-forward deploy/rauthy 8025:8025`. The Rauthy admin password is in the `perampa-secrets` Secret (`RAUTHY_ADMIN_PASSWORD`); social providers are added in the Rauthy admin UI.
- **Registry (stg/prd only):** the GHCR package must be public (or the cluster needs an image pull secret) for the k3s cluster to pull the image.

- **Crates:** `rmcp` + `axum` (MCP streamable HTTP), `sqlx` (Postgres, migrations embedded in the binary and run at startup), Typst as a library for PDFs.
- **PDF:** very light template, fonts loaded once at startup, stamp resized very small before storing (upload limit 16 MB). Expected compile time is tens of milliseconds; measure it.
- **Auth:** the server is an OAuth resource server; validate Rauthy tokens, publish protected-resource metadata, answer 401 with discovery hints when unauthenticated. Rauthy must have CIMD and DCR enabled so Claude, ChatGPT and Gemini register themselves.
- **Token lifetimes** (Rauthy settings, configurable, typical MCP/OAuth defaults): access token 1 hour, refresh token 30 days with rotation (single-use, replaced on each refresh), authorization code 10 minutes. Short-lived access tokens with refresh, not very short. MCP clients refresh silently, so users rarely sign in again.
- **Observability:** JSON logs on stdout, health endpoint for Kubernetes probes.
- **Tests:** unit tests are required for both parts. Rust: the built-in test framework (`cargo test`). React landing page: Vitest (with React Testing Library). Both run inside the Docker build test stage on pull requests (see CI/CD), and failing tests fail the image. Write tests together with the code, never leave new logic untested.
- **Dates and times:** stored in UTC and returned by the MCP server in UTC (ISO 8601); converting to the user's timezone is the agent's job. This includes the calendar date printed on the quote PDF and in its file name: it is the UTC date. No timezone setting.
- **Encryption:** sensitive data is encrypted at field level before it is stored: the customer CNP, the service stamp image and the service logo (authenticated encryption, for example AES-256-GCM). The key is generated by Helm on first install like the other secrets and must survive upgrades (losing it makes the data unreadable). Encrypted fields cannot be searched.
- **Identifiers:** database identifiers are UUIDs (not guessable), never sequential integers. Quote numbers (`DEV 001`) are a separate per-service counter.
- **Deletion:** always soft, for everything (services, members, customers, cars, quotes, catalog items, stamps, logos). Rows get a deletion timestamp and stay in the database, and all queries must exclude deleted rows by default. Never run a hard `DELETE` on business data. There is no restore command: soft-deleted data just stays in the database (for the operator to recover by hand if ever needed).
- **GDPR erasure:** done by hand. A person asks by email and the maintainer deletes the data manually in the database.
- **Audit fields:** quotes keep created-by, updated-by and timestamps.
- **`.gitignore`:** be careful. At minimum ignore the exported dev CA certificate folder, kubeconfigs, local values files, `.env` files, `target/`, `node_modules/`, build output.
