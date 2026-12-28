import { tr } from '@/i18n'
import { nativeCall } from './native'

/** Gives the tray's menu its words in the page's language. */
export async function nameTray(): Promise<void> {
  await nativeCall('set_tray_texts', { texts: {
    open: tr('desktop.trayOpen'), showCompanion: tr('desktop.trayShow'), hideCompanion: tr('desktop.trayHide'),
    quit: tr('desktop.trayQuit'), quitAndStop: tr('desktop.trayQuitAndStop'),
  } })
}
