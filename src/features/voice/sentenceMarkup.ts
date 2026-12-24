/** Sound tags a sentence may contain; MiniMax speech-2.8 models turn them into sounds. */
export const SOUND_TAGS = ["laughs", "chuckle", "sighs", "gasps", "emm", "humming"] as const;
/** Pause lengths offered by the editor, in seconds. The backend allows at most 2. */
export const PAUSE_SECONDS = [0.3, 0.5, 1] as const;

const ALL_SOUND_TAGS =
  /\((?:laughs|chuckle|coughs|clear-throat|groans|breath|pant|inhale|exhale|gasps|sniffs|sighs|snorts|burps|lip-smacking|humming|hissing|emm|sneezes)\)/gi;
const PAUSE_MARKER = /<#[^<>]*#>/g;

export const soundTag = (name: string) => `(${name})`;
export const pauseMarker = (seconds: number) => `<#${seconds}#>`;

/** The sentence as it is shown and as a voice without these features reads it. */
export function stripMarkup(text: string): string {
  return text.replace(PAUSE_MARKER, " ").replace(ALL_SOUND_TAGS, " ");
}
