// Stand-in for talker.js (editor <-> iframe messaging); not used when rendering patches.
export default { default: class { constructor() {} send() { return Promise.resolve(); } onMessage() {} } };
