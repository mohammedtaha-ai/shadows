// One job: the words that wait in this browser to go back to a work's agent.

import { readWords, workPlace } from '../kept-words'

export const waitingWords = (workId: string): string => readWords(workPlace(workId))?.text ?? ''
