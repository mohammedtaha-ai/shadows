// One job: writing what is said on a call into its conversation, each utterance once and in the
// order they began.

export type Speaker = 'person' | 'voice'
type Write = (commandId: string, by: Speaker, text: string) => Promise<void>

interface Utterance {
  id: string
  by: Speaker
  text: string
  over: boolean
}

/** The waits before a write is tried again; after the last the words are given up. */
const WAITS = [1_000, 4_000, 10_000]

export class Talk {
  private readonly write: Write
  private readonly lost: () => void
  private saying: Utterance[] = []
  private writing: Promise<void> = Promise.resolve()

  /** `lost` is told when words could not be written. */
  constructor(write: Write, lost: () => void) {
    this.write = write
    this.lost = lost
  }

  hear(id: string, by: Speaker, text: string) {
    const known = this.saying.find(one => one.id === id)
    if (known !== undefined) {
      known.text += text
      return
    }
    // Whoever begins again has finished what they said before.
    this.finish(one => one.by === by)
    this.saying.push({ id, by, text, over: false })
  }

  over(id: string) { this.finish(one => one.id === id) }

  /** Ends what is being said, by `by` alone when given, and waits until it is written. */
  async settle(by?: Speaker): Promise<void> {
    this.finish(one => by === undefined || one.by === by)
    await this.writing
  }

  private finish(which: (one: Utterance) => boolean) {
    for (const one of this.saying) if (which(one)) one.over = true
    // One still being said holds back those that began after it.
    while (this.saying[0]?.over) {
      const { by, text } = this.saying.shift()!
      if (text.trim() !== '') this.writing = this.writing.then(() => this.keep(by, text.trim()))
    }
  }

  private async keep(by: Speaker, text: string) {
    const commandId = crypto.randomUUID()
    for (const wait of [...WAITS, null]) {
      try {
        return await this.write(commandId, by, text)
      } catch {
        if (wait === null) return this.lost()
        await new Promise(resolve => setTimeout(resolve, wait))
      }
    }
  }
}
