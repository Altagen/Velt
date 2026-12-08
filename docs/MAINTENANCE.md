# Maintenance

Upgrades that are not a version bump, and why each one waits. A Dependabot PR for one of
these is closed with a link here; the work is done once, deliberately, and this file says
where it stands.

## Vite 8 and @sveltejs/vite-plugin-svelte 7

Vite 8 builds with Rolldown and Oxc instead of esbuild. `vite.config.ts` relies on
esbuild in two places:

- `esbuild.keepNames: true` — method names survive minification, which Svelte 5's reactive
  proxies need at run time. Vite 8 has no `esbuild` options; the Oxc equivalent has to be
  found and its effect checked in the running app, not only in a build.
- `build.minify: 'esbuild'` — esbuild is now a separate package Vite 8 does not install.

The plugin 7 goes with Vite 8 (its inspector is pinned to the plugin's major).

## TypeScript 7

`svelte-check` 4 accepts TypeScript 5 and 6 only (`peerDependencies`), so `npm ci` refuses
TypeScript 7 beside it. It waits for a `svelte-check` release that takes it.

## KaTeX 0.19

One low-severity advisory (GHSA-238p-pmpm-9mq7, prototype pollution) is fixed in KaTeX
0.19, a major version, and Mermaid depends on the vulnerable range. CI fails on high
severity, not on this one.

## Linux arm64

No Linux arm64 build is published, while `velt.repo` in Ora's registry maps `aarch64` for
macOS: `ora install velt` on an arm64 Linux machine fails at the download. A release job
for `aarch64-unknown-linux-gnu` closes it.
