import { docsSchema } from '@astrojs/starlight/schema'
import { defineCollection } from 'astro:content'
import { glob } from 'astro/loaders'
import { changelog } from './changelog'

export const collections = {
  changelog,
  docs: defineCollection({
    loader: glob({ base: '../docs', pattern: ['usage.md', '*/README.md'] }),
    schema: docsSchema(),
  }),
}
