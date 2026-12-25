# Docs site

Source for [shortas.work](https://shortas.work/). It is a Jekyll site that GitHub Pages serves from this directory.

## Preview locally

```bash
cd docs
bundle install
bundle exec jekyll serve
```

Then open <http://localhost:4000>.

## Layout

- One page per directory (`architecture/index.md` → `/architecture/`).
- `_layouts/professional-theme.html` is the only layout.
- `architecture/click-journey.html` is a standalone page without a layout. `architecture/click-journey.png` is its screenshot at 1440px wide: retake it when the page changes.
- Top navigation comes from `navigation` in `_config.yml`.
