// One job: what the voice was given to tell the person and may not have told yet, so a call that
// goes on over a new line loses none of it.

interface News {
  text: string
  /** The utterance that tells it; null until the voice begins one. */
  teller: string | null
}

export class Owed {
  private news: News[] = []
  private speaking: string | null = null

  add(text: string) { this.news.push({ text, teller: null }) }

  /** The voice says words of the utterance `id`; one that begins now tells what came before it. */
  speaks(id: string) {
    if (id === this.speaking) return
    this.speaking = id
    for (const one of this.news) one.teller ??= id
  }

  /** The utterance `id` was said to its end. */
  over(id: string) { this.news = this.news.filter(one => one.teller !== id) }

  /** What was not told to its end, for a new line to be given again. */
  untold(): string[] {
    for (const one of this.news) one.teller = null
    return this.news.map(one => one.text)
  }
}
