export function releaseNotes(githubNotes) {
  const groups = { 新增: [], 改进: [], 修复: [] }
  for (const [, title] of githubNotes.matchAll(/^\* (.+?) by @\S+ in https:\/\/github\.com\/\S+\/pull\/\d+$/gm)) {
    const [, type, subject] = /^(\w+)(?:\([^)]+\))?!?:\s+(.+)$/.exec(title) ?? []
    if (['build', 'chore', 'ci', 'docs', 'test'].includes(type)) continue
    const category = type === 'feat' ? '新增' : type === 'fix' ? '修复' : '改进'
    groups[category].push(`* ${subject ?? title}`)
  }

  const summary = Object.entries(groups)
    .filter(([, items]) => items.length)
    .map(([category, items]) => `### ${category}\n\n${items.join('\n')}`)
  const changes = githubNotes.replace(/^(#{1,5}) /gm, '#$1 ')
  return ['<!-- app-summary -->', ...summary, `<details><summary>完整变更记录</summary>\n\n${changes}\n\n</details>`].join('\n\n')
}
