# Team Day website

https://team-day.netlify.app/ and https://luckyman147.github.io/shareluck/

One page with one 3D scene. The coloured strip of the sidebar is a day: it leaves the screen, lies flat, and closes into the ring of the round button.

```
npm ci
npm run dev
npm run build && npm test
```

- `src/day.ts`: the sample day.
- `src/ribbon.ts`: the day as bars that can lie straight or bend into a ring.
- `src/scene.ts`: one camera view for each part of the page. It draws only while something moves.
- `src/french.ts`: the French texts. The English ones are in `index.html`.
- `public/app/`: pictures of the real app with sample tasks.

For a new version of the app, change `src/downloads.ts` after the files are in the release, and the file names in `tests/use.mjs`. Every push to `main` updates GitHub Pages. Netlify gets the folder `dist`, built with `SITE_BASE=/`.
