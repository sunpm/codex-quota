import { spawnSync } from 'node:child_process'
import { readFile } from 'node:fs/promises'
import { fileURLToPath } from 'node:url'
import { defineCollection } from 'astro:content'

function readTagDates(repository: URL) {
  const { status, stdout } = spawnSync(
    'git',
    ['--git-dir=.git', 'for-each-ref', '--format=%(refname:strip=2) %(taggerdate:short)', 'refs/tags/v*'],
    { cwd: repository, encoding: 'utf8' },
  )
  const dates = new Map<string, string>()
  if (status === 0) {
    for (const line of stdout.trimEnd().split('\n')) {
      const [tag, day] = line.split(' ')
      if (day) dates.set(tag, day)
    }
  }
  return dates
}

export const changelog = defineCollection({
  loader: {
    name: 'release-history',
    async load({ config, renderMarkdown, store, watcher }) {
      const source = new URL('../CHANGELOG.md', config.root)

      async function loadHistory() {
        const markdown = await readFile(source, 'utf8')
        const tagDates = readTagDates(new URL('.', source))
        const body = markdown
          .replace(/^# [^\n]+\n/, '')
          .replace(/^## \[.+$/gm, (heading) => {
            const tags = heading.matchAll(/\/releases\/tag\/([^)]+)\)/g)
            const dates = new Set(Array.from(tags, ([, tag]) => tagDates.get(tag)))
            const [date] = dates
            if (dates.size !== 1 || !date) return heading
            return `${heading}\n\n<p class="release-tag-date">标签日期 <time datetime="${date}">${date}</time></p>`
          })
          .replace(/^### What's Changed$|^#### 更新内容$/gm, '')
          .replace(/^(\* )(?:feat|fix|docs|refactor|perf|chore|build|ci|test|style)(?:\([^)\n]+\))?!?: /gm, '$1')
          .replace(/ by @[\w-]+ in (https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/pull\/(\d+))$/gm, ' [#$2]($1)')
          .replace(/^\*\*Full Changelog\*\*: (\S+)$/gm, '[比较版本改动]($1)')
          .replace(/\]\(docs\//g, '](https://github.com/sunpm/codex-quota/blob/main/docs/')

        const latest = body.split(/^## /m, 2)[1].split('<details>', 1)[0]
        const updates = Array.from(latest.matchAll(/^\* (.+)$/gm), ([, line]) => line.replace(/ \[#\d+\]\(.+\)$/, '')).slice(0, 3)
        const rendered = await renderMarkdown(body, { fileURL: source })
        store.set({ id: 'versions', data: { updates }, rendered })
      }

      await loadHistory()
      const path = fileURLToPath(source)
      watcher?.add(path)
      watcher?.on('change', (changed) => {
        if (changed === path) return loadHistory()
      })
    },
  },
})
