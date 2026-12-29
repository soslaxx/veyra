# Lucide

The 92 PNGs in this directory come from the [Lucide](https://lucide.dev/) icon set, distributed as [lucide-static 0.544.0](https://registry.npmjs.org/lucide-static/-/lucide-static-0.544.0.tgz). See [LICENSE](LICENSE) for the ISC and MIT notices.

The tarball was checked against the [npm registry integrity record](https://registry.npmjs.org/lucide-static/0.544.0) before unpacking.

```
sha512-2PkMTYcjQkIzYbd5u2g7UtRaNDP7dLQT107MmYBdvnZZCO3Vj0nqH6HA5AkUS2Era8D1ITb/UxrOkfdH/qN2Ag==
```

Each filename maps to the SVG of the same name under `package/icons/`. The geometry is unchanged. For the Veyra masks the stroke uses white at 1.8 units in the original 24-unit view box. We rendered each SVG with resvg 0.45.1 onto a transparent 320 × 320 surface and averaged each 4 × 4 block of coverage into one pixel of an 80 × 80 PNG. The app applies the foreground color at paint time.
