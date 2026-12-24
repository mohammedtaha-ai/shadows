import { useMessages } from '@/i18n'
import { browserMessages } from './messages'
import { ExternalLink, Globe } from 'lucide-react'
import { useState } from 'react'
import { buttonVariants } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { toAddress } from './address'

export function BrowserElsewhere({ ask }: { ask?: string }) {
  const t = useMessages(browserMessages)
  const [typed, setTyped] = useState<string>()
  const text = typed ?? ask ?? ''
  const address = toAddress(text)
  return (
    <form className="flex flex-1 flex-col items-center justify-center gap-4 p-6 text-center" onSubmit={event => {
      event.preventDefault()
      if (address !== null) window.open(address, '_blank', 'noopener,noreferrer')
    }}>
      <span className="grid size-12 place-items-center rounded-2xl bg-accent text-accent-foreground"><Globe className="size-5" aria-hidden /></span>
      <div className="max-w-xs space-y-1">
        <h3 className="text-sm font-medium">{t('pagesOpenInANewTab')}</h3>
        <p className="text-xs text-muted-foreground">{t('theBuiltInBrowserBesideThe')}</p>
      </div>
      <div className="flex w-full max-w-sm gap-2">
        <Input aria-label={t('address')} dir="ltr" placeholder={t('addressHint')} value={text} onChange={event => setTyped(event.target.value)} />
        <a className={buttonVariants({ variant: 'default' })} href={address ?? undefined} aria-disabled={address === null}
          target="_blank" rel="noreferrer noopener"><ExternalLink aria-hidden /> {t('open')}</a>
      </div>
    </form>
  )
}
