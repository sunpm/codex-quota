import starlight from '@astrojs/starlight'
import { defineConfig } from 'astro/config'
import desktop from '../vite.config.ts'

export default defineConfig({
  site: 'https://sunpm.github.io',
  base: '/codex-quota',
  devToolbar: { enabled: false },
  integrations: [
    starlight({
      title: 'Codex Quota',
      defaultLocale: 'root',
      locales: { root: { label: '简体中文', lang: 'zh-CN' } },
      logo: { src: '../src-tauri/icons/128x128.png' },
      favicon: '/favicon.png',
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/sunpm/codex-quota' }],
      sidebar: [
        { label: '开始使用', items: [
          { label: '下载与安装', link: '/install/' },
          { slug: 'usage' },
        ] },
        { label: '使用指南', items: [
          { slug: 'usage/analysis' },
          { slug: 'usage/quota' },
          { slug: 'usage/notifications' },
          { slug: 'usage/data' },
        ] },
        { slug: 'usage/faq' },
        { label: '更新日志', link: '/changelog/' },
      ],
      components: {
        Header: './src/components/Header.astro',
        Hero: './src/components/DownloadHero.astro',
      },
      customCss: ['./src/theme.css'],
    }),
  ],
  vite: {
    plugins: desktop.plugins,
    resolve: desktop.resolve,
    server: { fs: { allow: ['.', '../docs', '../src-tauri/icons', '../src', '../node_modules', '../package.json', '../crates/quota-core/src/official-pricing.json'] } },
    build: { license: { fileName: 'licenses.md' } },
  },
})
