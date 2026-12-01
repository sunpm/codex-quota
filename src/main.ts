import { createApp, watch } from 'vue'
import { locale } from './lib/i18n'
import App from './App.vue'
import './style.css'
watch(locale, value => { document.documentElement.lang = value }, { immediate: true })
createApp(App).mount('#app')
