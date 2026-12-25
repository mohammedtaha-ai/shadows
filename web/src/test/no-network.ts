// One job: no test reaches the network. The client's default address is the program the person
// is working in, and a call left over from a page a test closed would arrive there.

const refuse = () => Promise.reject(new TypeError('tests have no network'))

globalThis.fetch = refuse
if (typeof window !== 'undefined') window.fetch = refuse
