import type { EngineInterface, Register } from 'claude-code'

import { changedRoots, markChanged } from './changed'
import { forget, rootOf, track, watchBash } from './detect'
import { groups } from './listing'
import { listingPane, listingText } from './view'
import { displayName, openUrl, parentDir } from './workspace'

const PANE = 'session'
const PANE_OPEN = { id: PANE, title: 'Session workspaces' }
const COMMAND = 'jayjay-session'

async function openInJayJay($: EngineInterface, root: string): Promise<string> {
  const ran = await $.process.run(['open', openUrl(root)]).catch(() => undefined)
  const outcome = ran?.exitCode === 0 ? `Opened ${displayName(root)} in JayJay` : `Could not open ${root} in JayJay`
  $.ui.toast(outcome)

  return outcome
}

function showPane($: EngineInterface) {
  void $.ui.open(PANE_OPEN).catch(() => undefined)
}

async function note($: EngineInterface, roots: readonly string[], autoOpen: boolean) {
  if (roots.length === 0) return
  const { isFirst } = await markChanged($, roots)
  await track($, roots)
  if (isFirst && autoOpen) showPane($)
}

export const register: Register = (on, options) => {
  const autoOpen = options.autoOpenPanel !== false

  on('session.start', async ($, e, next) => {
    await $.command.register({
      name: COMMAND,
      description: 'List the jj workspaces this session changed, with their repositories\' other workspaces; with N, open row N in JayJay',
    })
    const roots = await changedRoots($)
    void rootOf($, await $.session.cwd())
      .then(here => track($, here === undefined ? roots : [here, ...roots]))
      .catch(() => undefined)
    if (e.isInteractive && autoOpen && roots.length > 0) showPane($)

    return next(e)
  })

  on('session.end', ($, e, next) => {
    forget()

    return next(e)
  })

  on('tool.call', async ($, e, next) => {
    if (e.tool === 'Bash') {
      const changed = await watchBash($)
      const ran = await next(e)
      void changed()
        .then(roots => note($, roots, autoOpen))
        .catch(() => undefined)

      return ran
    }
    const path = e.tool === 'Edit' || e.tool === 'Write' ? e.file_path : e.tool === 'NotebookEdit' ? e.notebook_path : undefined
    const ran = await next(e)
    if (path !== undefined && ran.deny === undefined && !ran.isError) {
      void rootOf($, parentDir(path))
        .then(root => (root === undefined ? undefined : note($, [root], autoOpen)))
        .catch(() => undefined)
    }

    return ran
  }).catch(($, e, next) => next(e))

  on('command.run', { command: COMMAND }, async ($, e) => {
    const listed = await groups($, await changedRoots($))
    const picked = listed.flatMap(group => group.rows)[Number.parseInt(e.args.trim(), 10) - 1]
    if (picked) return { text: await openInJayJay($, picked.root) }
    showPane($)

    return { text: listingText(listed) }
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e) =>
    listingPane($.ui.resolve(e), await groups($, await changedRoots($)), root => void openInJayJay($, root)),
  )
}
