import { h } from 'vue'
import DefaultTheme from 'vitepress/theme'
import InstallSelector from './InstallSelector.vue'
import SiteFooter from './SiteFooter.vue'
import './custom.css'

export default {
  extends: DefaultTheme,
  Layout: () =>
    h(DefaultTheme.Layout, null, {
      'layout-bottom': () => h(SiteFooter)
    }),
  enhanceApp({ app }) {
    app.component('InstallSelector', InstallSelector)
  }
}
