import type { EngineInterface, RenderChildren } from 'claude-code'

import type { Group, Row } from './listing'
import { openUrl } from './workspace'

type Elements = Pick<ReturnType<EngineInterface['ui']['resolve']>, 'Box' | 'Button' | 'Text'>

const EMPTY = 'No workspaces changed yet.'

function fileCount({ files }: Row): string {
  return files === 0 ? '' : `${files} ${files === 1 ? 'file' : 'files'}`
}

export function listingText(listed: readonly Group[]): string {
  let number = 0
  const lines = listed.flatMap(group => [
    group.name,
    ...group.rows.map(row => {
      const summary = [row.subject || '(no description)', row.ago, fileCount(row)].filter(Boolean).join(' · ')
      return `  ${++number}. ${row.isChanged ? '✓' : ' '} ${row.name}: ${row.prefix}${row.rest}  ${summary}  ${openUrl(row.root)}`
    }),
  ])

  return lines.length === 0 ? EMPTY : lines.join('\n')
}

export function listingPane({ Box, Button, Text }: Elements, listed: readonly Group[], open: (root: string) => void) {
  const line = (left: RenderChildren, right: string, indent = 0) => (
    <Box flexDirection="row" justifyContent="space-between" paddingLeft={indent}>
      <Box flexShrink={1}>{left}</Box>
      <Box flexShrink={0} marginLeft={2}>
        <Text dimColor>{right}</Text>
      </Box>
    </Box>
  )
  let number = 0

  return (
    <Box flexDirection="column">
      {listed.length === 0 && <Text dimColor>{EMPTY}</Text>}
      {listed.map(group => (
        <Box key={group.rows[0]?.root} flexDirection="column">
          <Text bold>{group.name}</Text>
          {group.rows.map(row => (
            <Button key={row.root} label={`${row.name}: ${row.prefix}${row.rest}`} hotkey={++number <= 9 ? String(number) : undefined} onPress={() => open(row.root)}>
              <Box flexDirection="column" width="100%">
                {line(
                  <Text wrap="truncate-end">
                    <Text color="success">{row.isChanged ? '✓ ' : '  '}</Text>
                    <Text bold={row.isChanged} dimColor={!row.isChanged}>{row.name}:</Text>{' '}
                    <Text bold={row.isChanged} color="magenta">{row.prefix}</Text>
                    <Text dimColor>{row.rest}</Text>
                  </Text>,
                  row.ago,
                )}
                {line(<Text dimColor italic={row.subject === ''} wrap="truncate-end">{row.subject || '(no description)'}</Text>, fileCount(row), 2)}
              </Box>
            </Button>
          ))}
        </Box>
      ))}
    </Box>
  )
}
