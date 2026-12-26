import { defineConfig } from 'vitepress'

// Default to the site root. Set DOCS_BASE at build time (for example
// DOCS_BASE=/lamalang/) when the site is served from a sub-path.
const base = process.env.DOCS_BASE ?? '/'

export default defineConfig({
  base,
  title: 'Lama',
  description: 'Documentation for the Lama programming language.',
  lang: 'en-US',
  srcExclude: ['internal/**'],
  appearance: true,
  // Rustdoc output is copied into docs/.vitepress/dist/api by the deploy workflow.
  ignoreDeadLinks: [/\/api\/lama\//],
  head: [
    ['link', { rel: 'icon', type: 'image/png', sizes: '32x32', href: `${base}assets/favicon-32.png` }],
    ['link', { rel: 'icon', type: 'image/png', sizes: '16x16', href: `${base}assets/favicon-16.png` }],
    ['meta', { name: 'theme-color', content: '#161B22' }],
    ['meta', { property: 'og:title', content: 'Lama documentation' }],
    ['meta', { property: 'og:description', content: 'Language reference, CLI, standard library, and backend status for Lama.' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:image', content: `${base}assets/og-llama.jpg` }],
    ['meta', { property: 'og:image:width', content: '1200' }],
    ['meta', { property: 'og:image:height', content: '630' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
    ['meta', { name: 'twitter:image', content: `${base}assets/og-llama.jpg` }]
  ],
  themeConfig: {
    logo: '/assets/navbar-logo.png',
    siteTitle: 'Lama',
    socialLinks: [
      { icon: 'github', link: 'https://github.com/lamalang/lamalang' },
      { icon: 'discord', link: 'https://discord.gg/kUmxBef7Y' },
      { icon: 'linkedin', link: 'https://www.linkedin.com/in/abdulhakim-hamdi' },
      { icon: 'x', link: 'https://x.com/Trezone_301' },
      { icon: 'bluesky', link: 'https://bsky.app/profile/trezone3t.bsky.social' }
    ],
    search: {
      provider: 'local'
    },
    nav: [
      {
        text: 'Getting Started',
        items: [
          { text: 'Install', link: '/getting-started/install' },
          { text: 'Quickstart', link: '/getting-started/quickstart' },
          { text: 'CLI Reference', link: '/getting-started/cli' }
        ]
      },
      {
        text: 'Language',
        items: [
          { text: 'Language Guide', link: '/language-guide' },
          { text: 'Syntax', link: '/language/syntax' },
          { text: 'Types', link: '/language/types' },
          { text: 'Operators', link: '/language/operators' },
          { text: 'Control Flow', link: '/language/control-flow' },
          { text: 'Strings', link: '/language/strings' },
          { text: 'Collections', link: '/language/collections' },
          { text: 'Functions', link: '/language/functions' },
          { text: 'Lambdas', link: '/language/lambdas' },
          { text: 'State Machines', link: '/language/state-machines' },
          { text: 'Structs & Objects', link: '/language/objects' },
          { text: 'Blueprints & Impl', link: '/language/blueprints' },
          { text: 'Handles', link: '/language/handles' },
          { text: 'Attributes', link: '/language/attributes' },
          { text: 'Enums', link: '/language/enums' },
          { text: 'Pattern Matching', link: '/language/pattern-matching' },
          { text: 'Modules', link: '/language/modules' },
          { text: 'Visibility', link: '/language/visibility' },
          { text: 'Errors & Result', link: '/language/errors' },
          { text: 'Memory & Ownership', link: '/language/memory' },
          { text: 'Compile-Time', link: '/language/compile-time' },
          { text: 'Macros', link: '/language/macros' },
          { text: 'FFI & Native C', link: '/language/ffi' }
        ]
      },
      {
        text: 'Standard Library',
        items: [
          { text: 'Overview', link: '/stdlib' },
          { text: 'std', link: '/stdlib/std' },
          { text: 'types', link: '/stdlib/types' },
          { text: 'fmt', link: '/stdlib/fmt' },
          { text: 'collections', link: '/stdlib/collections' },
          { text: 'document', link: '/stdlib/document' },
          { text: 'html', link: '/stdlib/html' },
          { text: 'http', link: '/stdlib/http' },
          { text: 'sql', link: '/stdlib/sql' }
        ]
      },
      {
        text: 'Reference',
        items: [
          { text: 'Projects & Lama.toml', link: '/projects' },
          { text: 'Backends & Limitations', link: '/backends' },
          { text: 'Release Notes', link: '/release-notes' },
          { text: 'Roadmap', link: '/roadmap' }
        ]
      }
    ],
    sidebar: [
      {
        text: 'Getting Started',
        items: [
          { text: 'Install', link: '/getting-started/install' },
          { text: 'Quickstart', link: '/getting-started/quickstart' },
          { text: 'CLI Reference', link: '/getting-started/cli' }
        ]
      },
      {
        text: 'Language Guide',
        items: [
          { text: 'Overview', link: '/language-guide' },
          {
            text: 'Basics',
            items: [
              { text: 'Syntax', link: '/language/syntax' },
              { text: 'Declarations & Inference', link: '/language/declarations' },
              { text: 'Types', link: '/language/types' },
              { text: 'Operators', link: '/language/operators' },
              { text: 'Control Flow', link: '/language/control-flow' }
            ]
          },
          {
            text: 'Strings & Collections',
            items: [
              { text: 'Strings', link: '/language/strings' },
              { text: 'Collections', link: '/language/collections' }
            ]
          },
          {
            text: 'Functions, Lambdas & State Machines',
            items: [
              { text: 'Functions', link: '/language/functions' },
              { text: 'Lambdas', link: '/language/lambdas' },
              { text: 'State Machines', link: '/language/state-machines' }
            ]
          },
          {
            text: 'Structures & OOP',
            items: [
              { text: 'Structs & Objects', link: '/language/objects' },
              { text: 'Blueprints & Impl', link: '/language/blueprints' },
              { text: 'Handles', link: '/language/handles' },
              { text: 'Attributes', link: '/language/attributes' }
            ]
          },
          {
            text: 'Enums & Pattern Matching',
            items: [
              { text: 'Enums', link: '/language/enums' },
              { text: 'Pattern Matching', link: '/language/pattern-matching' }
            ]
          },
          {
            text: 'Modules & Visibility',
            items: [
              { text: 'Modules', link: '/language/modules' },
              { text: 'Visibility', link: '/language/visibility' }
            ]
          },
          {
            text: 'Errors & Memory',
            items: [
              { text: 'Errors & Result', link: '/language/errors' },
              { text: 'Memory & Ownership', link: '/language/memory' }
            ]
          },
          {
            text: 'Metaprogramming & FFI',
            items: [
              { text: 'Compile-Time', link: '/language/compile-time' },
              { text: 'Macros', link: '/language/macros' },
              { text: 'FFI & Native C', link: '/language/ffi' }
            ]
          }
        ]
      },
      {
        text: 'Standard Library',
        items: [
          { text: 'Overview', link: '/stdlib' },
          {
            text: 'Core',
            items: [
              { text: 'std', link: '/stdlib/std' },
              { text: 'error', link: '/stdlib/error' }
            ]
          },
          {
            text: 'types',
            items: [
              { text: 'Overview', link: '/stdlib/types' },
              { text: 'primitives', link: '/stdlib/types/primitives' },
              { text: 'option', link: '/stdlib/types/option' },
              { text: 'result', link: '/stdlib/types/result' },
              { text: 'error', link: '/stdlib/types/error' },
              { text: 'comptime', link: '/stdlib/types/comptime' },
              {
                text: 'collections',
                items: [
                  { text: 'Overview', link: '/stdlib/types/collections' },
                  { text: 'array', link: '/stdlib/types/collections/array' },
                  { text: 'array_string', link: '/stdlib/types/collections/array_string' },
                  { text: 'char_impl', link: '/stdlib/types/collections/char_impl' },
                  { text: 'iterator', link: '/stdlib/types/collections/iterator' },
                  { text: 'pointers', link: '/stdlib/types/collections/pointers' }
                ]
              }
            ]
          },
          {
            text: 'fmt',
            items: [
              { text: 'Overview', link: '/stdlib/fmt' },
              { text: 'print', link: '/stdlib/fmt/print' },
              { text: 'convert', link: '/stdlib/fmt/convert' }
            ]
          },
          {
            text: 'collections',
            items: [
              { text: 'Overview', link: '/stdlib/collections' },
              { text: 'list', link: '/stdlib/collections/list' },
              { text: 'map', link: '/stdlib/collections/map' },
              { text: 'set', link: '/stdlib/collections/set' }
            ]
          },
          { text: 'string', link: '/stdlib/string' },
          { text: 'range', link: '/stdlib/range' },
          { text: 'math', link: '/stdlib/math' },
          { text: 'time', link: '/stdlib/time' },
          { text: 'mem', link: '/stdlib/mem' },
          { text: 'thread', link: '/stdlib/thread' },
          { text: 'net', link: '/stdlib/net' },
          { text: 'io', link: '/stdlib/io' },
          {
            text: 'document',
            items: [
              { text: 'Overview', link: '/stdlib/document' },
              { text: 'core', link: '/stdlib/document/core' },
              { text: 'htmldoc', link: '/stdlib/document/htmldoc' },
              { text: 'jsondoc', link: '/stdlib/document/jsondoc' }
            ]
          },
          {
            text: 'html',
            items: [
              { text: 'Overview', link: '/stdlib/html' },
              { text: 'node', link: '/stdlib/html/node' },
              { text: 'parser', link: '/stdlib/html/parser' },
              { text: 'htmx', link: '/stdlib/html/htmx' }
            ]
          },
          {
            text: 'http',
            items: [
              { text: 'Overview', link: '/stdlib/http' },
              { text: 'request', link: '/stdlib/http/request' },
              { text: 'response', link: '/stdlib/http/response' },
              { text: 'server', link: '/stdlib/http/server' },
              { text: 'router', link: '/stdlib/http/router' }
            ]
          },
          { text: 'toml', link: '/stdlib/toml' },
          { text: 'sql', link: '/stdlib/sql' },
          {
            text: 'Status',
            items: [
              { text: 'color (Planned)', link: '/stdlib/color' },
              { text: 'coroutine (Paused)', link: '/stdlib/coroutine' }
            ]
          }
        ]
      },
      {
        text: 'Reference & Tooling',
        items: [
          { text: 'Projects & Lama.toml', link: '/projects' },
          { text: 'Backends & Limitations', link: '/backends' },
          { text: 'Release Notes', link: '/release-notes' },
          { text: 'Roadmap', link: '/roadmap' }
        ]
      },
      {
        text: 'Architecture / Internals',
        collapsed: true,
        items: [
          { text: 'Compiler', link: '/compiler' },
          {
            text: 'Compiler API Docs (Rustdoc)',
            link: '/api/lama/index.html',
            target: '_self'
          }
        ]
      }
    ],
    outline: {
      level: [2, 3]
    },
    docFooter: {
      prev: true,
      next: true
    }
  }
})
