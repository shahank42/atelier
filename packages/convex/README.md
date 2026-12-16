# Atelier Cloud (Convex)

Backend for sign-in, the list of your computers, and notifications. Functions live in `convex/`.

## Env vars

- `ATELIER_CLOUD_URL`: the deployment URL, the same value as `CONVEX_URL` (ends in `.convex.cloud`). Set it on the desktop app; signing in there links this computer's server. A headless server needs it too, with `ATELIER_CLOUD_TOKEN`. The token is used once, to register; after that the server signs its own calls with the secret Convex handed back. The server saves that secret in its database, so remove `ATELIER_CLOUD_TOKEN` after the first start: restarts then reconnect on their own, and an expired token left in the environment stops the server from starting.
- `CONVEX_DEPLOYMENT`, `CONVEX_URL`, `CONVEX_SITE_URL`: written to `.env.local` by `convex dev`. Not committed.
- Deployment secrets (`JWT_PRIVATE_KEY`, `JWKS`, `SITE_URL`) live on the Convex deployment, not in this repo. Set with `bunx convex env set`.

## Develop and deploy

```sh
cd packages/convex
bunx convex dev --once          # push functions to the dev deployment
bunx convex deploy              # push to the production deployment (ask first)
```

`convex dev --once` regenerates `convex/_generated/`. Commit that folder.

## Auth

Password provider only (`convex/auth.ts`). Sign-in goes through the `auth:signIn` action with `provider: "password"`.

## Smoke test

`curl -X POST "$ATELIER_CLOUD_URL/api/action" -H 'Content-Type: application/json' -d '{"path":"auth:signIn","args":{"provider":"password","params":{"email":"...","password":"...","flow":"signIn"}},"format":"json"}'`

Then call `nodes:register` (a mutation) with `Authorization: Bearer <token>`.
