import '@fontsource/dm-sans/latin-400.css'
import '@fontsource/dm-sans/latin-500.css'
import '@fontsource/dm-sans/latin-600.css'
import '@fontsource/dm-sans/latin-700.css'
import '@fontsource/dm-mono/latin-400.css'
import './base.css'
import { mount } from 'svelte'
import GitPanel from './GitPanel.svelte'

mount(GitPanel, { target: document.getElementById('app')! })
