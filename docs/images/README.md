# Pictures

The pictures of the [README](../../README.md). All show output of this repository, from its own
examples and built-in outlines. [`scripts/pictures.mjs`](../../scripts/pictures.mjs) makes them
again:

```sh
cargo build --release -p fptool
scripts/build-web.sh
node scripts/pictures.mjs            # or only some: node scripts/pictures.mjs density previewer
```

It needs Node 20 or later and Playwright with Chromium (`npm install -g playwright`,
`npx playwright install chromium`). No graphics card is needed. Look at every picture before
committing it.

| File | Shows |
| --- | --- |
| `packages.webp` | 3D view of the previewer for eight packages |
| `land-pattern.webp` | `fptool`'s SVG drawing of `examples/specs/qfn-odd.toml`; the labels of the vias are left out |
| `density.webp` | `fptool`'s SVG drawings of an SOIC-8 at the three density levels |
| `previewer.webp` | The web previewer |
