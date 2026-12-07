# KAIROS Mod Submit Worker (Cloudflare Workers + R2 Free Tier)

Zero-cost endpoint backing `/submit` (mod submissions validated by `blake3` + semver) and `/report` (DMCA / abuse reports) on the static KAIROS website.

## Setup (`R$ 0` Free Tier)

1. Create an R2 bucket named `kairos-mods` in the Cloudflare Dashboard (or `npx wrangler r2 bucket create kairos-mods`).
2. Deploy from this directory:
   ```bash
   cd deploy/workers/mod-submit
   npm install
   npx wrangler deploy
   ```
3. Copy the deployed `https://kairos-mod-submit.<subdomain>.workers.dev` URL into `NEXT_PUBLIC_MOD_SUBMIT_API` (via `tools/setup_prod.ps1` or GitHub Actions repository variables).
