// One job: the names a person typed, one on each line, without the empty lines and the repeated ones.

export const linesOf = (text: string): string[] => [...new Set(text.split('\n').map(line => line.trim()).filter(line => line !== ''))]
