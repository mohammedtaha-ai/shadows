// One job: a failure of the voice itself, named by the message that tells the person about it.

/** Each is a key of `voiceMessages`; what Core refuses stays an `ApiError`. */
export type VoiceProblem =
  | 'cannotRecord' | 'noMicrophone' | 'microphoneBlocked' | 'microphoneBusy' | 'microphoneLost' | 'offline'
  | 'nothingHeard' | 'notWrittenDown' | 'dictationStopped' | 'longest' | 'notSent' | 'noAnswer' | 'stillWaits'
  | 'audioNotPlayed' | 'replyNotRead' | 'noVoiceInBrowser' | 'noArabicVoice' | 'noEnglishVoice'

export class VoiceError extends Error {
  readonly code: VoiceProblem

  constructor(code: VoiceProblem, options?: { cause?: unknown }) {
    super(code, options)
    this.name = 'VoiceError'
    this.code = code
  }
}
