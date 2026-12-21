# Atelier

Atelier is a Rust and Rune workspace for desktop and Android. Sign in with the same email and password on each device to open your rooms and conversations.

## Start the desktop app

Install Bun and Rust with rustup. From the repository root, run

```sh
bun install
bun run dev
```

The app connects directly to the hosted [development deployment](https://dashboard.convex.dev/t/shounak-ghosh/atelier/little-bird-53). Create an account on first launch. Rooms and messages persist in that deployment. Use test data. The development deployment has a shared OpenRouter key, so AI requests can incur charges.

To select another deployment, set `CONVEX_URL` in your shell or in `packages/convex/.env.local`. Both clients read this variable. The shell takes precedence, followed by the package file and then `client/dev.env`. The app uses the public HTTPS address ending in `.convex.cloud`. Keep credentials in Convex.

## Development

- `bun run ready` checks TypeScript, lint, Rust, Convex behavior and headless desktop scenes. Screenshots go to `.artifacts/`.
- `bun run e2e:development` creates a test account and room on the configured development deployment and checks them with a second profile. It requires the CLI-generated deployment settings.
- `bun run android build` builds an arm64 APK with the Rune CLI, Android SDK, Kotlin and Java. Omit `build` to install and launch on a connected device with USB debugging enabled.

See [Convex setup](packages/convex/README.md) for backend changes and [Front Desk](docs/front-desk.md) for how replies work.

## Releases

Releases are manual. Once the [workflow](.github/workflows/release.yml) is on `main`, sign in to the GitHub CLI as the repository owner and run this from any branch in the checkout.

```sh
bun run release
```

GitHub builds the commit at the tip of remote `main` when you start the run. Local edits and other branches stay out of the release. Merges alone do nothing. You can also open **Actions → Release Atelier → Run workflow** and select `main`. Only the repository owner can start or retry the production job.

GitHub Actions runs `bun run ready`, builds an x86-64 Linux AppImage and Debian package and signs an arm64 Android APK. It checks the package versions and signing certificate before deploying Convex. Only a successful deployment proceeds to [GitHub Releases](https://github.com/shahank42/atelier/releases). Downloads include SHA-256 checksums.

The workflow run number determines the version `0.1.N` and the Android version code `N + 1`. Keep the workflow identity stable so Android updates stay monotonic. For a failed run, check which step failed before retrying. A failed upload after deployment leaves the new backend live. Keep it compatible with older installed clients.

The GitHub `production` environment allows only the `main` branch. It holds the `CONVEX_URL` and `ANDROID_CERT_SHA256` variables and the `CONVEX_DEPLOY_KEY`, `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD` secrets. Keep the Android signing key backed up privately. The workflow checks that the production key matches the endpoint compiled into both clients. Provider credentials stay in Convex.

Development Android builds install as Atelier Dev. If you installed an early debug APK with the production package ID, Android will reject the change of signer. Confirm your rooms are synced before uninstalling that debug APK. Uninstalling removes local settings.
