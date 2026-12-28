import './index.css'
import {startLanguage} from './i18n/language'

// Every module reads its texts as it loads, so the language comes first.
void startLanguage().then(async ()=>(await import('./start')).start())
