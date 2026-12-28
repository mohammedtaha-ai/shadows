/** The way a whole card reads, from its title; `dir="auto"` would not look past the parts that set their own. */
export const directionOf = (text: string) => /^[^\p{L}]*[\p{Script=Arabic}\p{Script=Hebrew}]/u.test(text) ? 'rtl' : 'ltr'
