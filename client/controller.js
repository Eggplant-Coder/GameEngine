// Compatibility for Node benchmark/training scripts and the old comparison page.
// The shipped Worker creates V2 explicitly. V1 is never bundled into the game.
if(typeof module!=='undefined'&&module.exports)require('../reference/v1.cjs');
else globalThis.LanePlayer=globalThis.RiftBots.Base;
