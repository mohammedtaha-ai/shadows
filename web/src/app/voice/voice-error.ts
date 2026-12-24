// One job: a failure of the voice itself, named by the message that tells the person about it.

/** Each is a key of `voiceMessages`; what Core refuses stays an `ApiError`. */
export type VoiceProblem =
  | 'cannotRecord' | 'noMicrophone' | 'microphoneBlocked'
  | 'nothingHeard' | 'notWrittenDown' | 'notSent' | 'noAnswer'
  | 'audioNotPlayed' | 'replyNotRead' | 'noVoiceInBrowser' | 'noVoiceForLanguage'

export class VoiceError extends Error {
  readonly code: VoiceProblem

  constructor(code: VoiceProblem, options?: { cause?: unknown }) {
    super(code, options)
    this.name = 'VoiceError'
    this.code = code
  }
}
