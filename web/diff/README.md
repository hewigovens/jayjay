# Pull request review

Renders any public GitHub pull request or comparison with [`@jayjay/review-web`](../review/README.md): open `/<owner>/<repo>/pull/<number>`, or swap `github.com` for this site's host in a pull request URL. Review marks and notes stay in the browser's IndexedDB, keyed by `github.com/<owner>/<repo>` and `pull/<number>`, so they carry across pushes the same way desktop marks carry across rewrites.

A Cloudflare Worker (`worker/`) answers `/api/<owner>/<repo>/pull/<number>` with the pull request's title, author, merge base, head, and file list with line counts and blob IDs, cached at the edge and in the browser for 60 seconds, or a day for a commit named by its full SHA, whose diff never changes. The file list comes from the pull request's `.diff` on github.com, which is outside the API rate limit, so a pull request takes the same few REST calls however many files it changes. The browser opens the review from the manifest alone and fetches a file's two sides from raw.githubusercontent.com, which is outside the API rate limit, when it is selected, along with the next ten files and the two before it, four at a time; files with more than 3,000 changed lines load only when opened, and nothing loads ahead with Save-Data on. A diff longer than 2,000 rows renders the rest on request. A file's review identity is its two blob IDs, so marks apply before its content loads. Everything else is static assets. A service worker (`sw.js`, versioned at build time) caches the page and its scripts, and the diff engine keeps its WASM packs in Cache Storage, so repeat visits load nothing but the pull request until the next deploy. `src/styles/page.css` sets the viewer's palette through the package's `--jj-` theme variables.

## Run

Build the WASM packs once as described in [web/review-host](../review-host/README.md#run), then from the repository root:

```sh
npm ci
cd web/diff
npm run dev        # Vite with the Worker in workerd; no service worker
npx vite build && npx vite preview   # the production build, with the service worker
npm test           # Vitest: URL parsing, GitHub mapping, bundle building
npm run check      # typecheck app and Worker, oxlint
```

## Deploy

When the site's limit runs out, the page offers **Sign in with GitHub**: a device-code sign-in through the JayJay OAuth app (`GITHUB_CLIENT_ID` in `wrangler.jsonc`), relayed by `/api/login/*` since GitHub's endpoints have no CORS. The token asks for no scope, stays in the reader's browser, and goes with each `/api` request so the reader spends their own 5,000-an-hour limit; the Worker refuses private repositories, so nothing private reaches the shared edge cache.

Review marks belong to **review mode**, one site-wide setting kept in the browser and off until the reader turns it on from the file list's tools, as in the desktop app. Off, file rows show a status badge and nothing marks, filters, or syncs reviewed files; notes stay. The file list's tools also turn on **one list**, another site-wide setting, which shows every file's diff in one scroll beside the file list, as the phone layout always does. Each file folds from its heading's chevron, Expand All and Collapse All act on every file, and picking a file from the list shows it alone until the toggle brings the list back, as in the desktop app.

In review mode the sync icon turns on **Viewed sync**: it signs in again asking for `public_repo`, which GitHub's `markFileAsViewed` mutation needs, and the browser then talks to GitHub's GraphQL API directly with that token (`src/github/ViewedSync.ts`). On each open, files checked Viewed on GitHub are marked reviewed here; marking a whole file reviewed here, or a hunk that completes or reopens it, checks or clears its box on GitHub. Turning sync on also checks the files already reviewed here. Unchecking a box on GitHub doesn't clear a local mark, and hunk marks have no GitHub equivalent. Signing out stops syncing.

A leading sidebar lists a pull request's commits, newest first, when it has more than one; the toolbar's first button hides it, and wherever it is hidden, as it always is at phone width, a row above the files names the selected commit and opens the same list. A commit's message opens expanded in the header; a pull request's body expands there on request. Picking one opens `/<owner>/<repo>/pull/<number>/commits/<sha>`, GitHub's own URL for it; the Worker answers that path under `/api` with the commit diffed against its first parent, and only for the pull request's own commits. A commit's marks and notes are its own, keyed by its SHA, and Viewed sync pauses there, since GitHub's boxes belong to the whole pull request.

A comparison opens the same way: `/<owner>/<repo>/compare/<base>...<head>`, or `/compare/<head>` against the default branch, as on GitHub. The Worker reads the merge base and commits from the compare API and the files from the comparison's `.diff`; marks are keyed by the range, so they carry across pushes to the head branch. Branches, tags, and commits work, including a fork's `owner:branch` or `owner:repo:branch`; GitHub's API has no two-dot form, so `a..b` offers the three-dot comparison instead. A comparison has no stack or Viewed sync. `/<owner>/<repo>/commit/<sha>` opens one commit against its first parent the same way, and any other path shows the landing page with the URL and the forms it can open.

**Open a diff or patch file** on the landing page, or dropping or pasting one there, reviews `git diff`, `jj diff --git`, `gh pr diff`, or single-commit `git format-patch` output at `/patch` without a request: `src/Patch.ts` parses it in the browser and nothing is uploaded. A patch carries only the lines around each change, so each side is rebuilt from its hunks with a `⋯` line standing in for each one between them, which keeps the line numbers; the viewer's All lines option is off there, and a patch made with fewer than three context lines shows those `⋯` lines as context. The review is keyed by the file's name, or by a hash of pasted text, and each file by a hash of its diff, so reopening a newer export of the same file keeps the marks of files that didn't change. The patch's text lives in the tab's memory, so reloading `/patch` returns to the landing page; IndexedDB keeps its marks and, like any review, its title, author, and file list, and a note keeps the lines it is anchored to.

Pull requests stacked through their base branches, each based on the head branch of the one below, as `gh stack` and jj bookmark stacks push them, get a stack icon listing them top first. The Worker follows the chain from the open pull request both ways with one `pulls?head=` or `pulls?base=` call a step, stops where a step finds none or several, and leaves `stack` out of the manifest when there's nothing to follow.

The landing page's sample pull requests (`src/github/samples.ts`) keep opening when the rate limit is spent: the Worker stores each one's manifest in the `STORE` KV namespace the first time it fetches it and serves that copy from then on. Pick closed or merged pull requests, which no longer change; delete a `sample:` key to refresh it.

**Share notes with an agent** posts the open notes and review marks to `/api/exports`, which keeps them in the `STORE` KV namespace for 2 hours under a random 128-bit ID and copies the link. `GET /api/exports/<id>` serves Markdown for an agent and `/api/exports/<id>.json` the raw export. Anyone with the link can read it.

`GITHUB_TOKEN` is optional: without it the Worker gets GitHub's unauthenticated 60 requests an hour per egress IP. Use a fine-grained token with no repository permissions; it only raises the limit to 5,000 an hour.

```sh
npx wrangler secret put GITHUB_TOKEN
npm run deploy
```

`wrangler.jsonc` serves it at `diff.hewig.dev`, a custom domain on the `hewig.dev` Cloudflare zone; the first deploy creates the DNS record and certificate.

Limits: public repositories only, other than through a diff file; at most 5,000 files; binary files other than images review as empty text.
