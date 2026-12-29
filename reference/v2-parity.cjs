'use strict';
const {createHash}=require('node:crypto');
const digest=()=>createHash('sha256');
// Hash the unmodified Rust team frames and the resulting input stream separately.
function run(sim,seed,mask,limit,make) {
  const frames=digest(),actions=digest();
  const sides=['Blue','Red'].map(team=>{
    const side=make(team,mask,seed),step=side.update.bind(side);
    side.update=frame=>{
      frames.update(JSON.stringify(frame));
      const batch=step(frame);
      actions.update(JSON.stringify([team,frame.shared.tick,batch]));
      return batch;
    };
    return side;
  });
  const roster=pairedRoster(seed).map(i=>sim.description.roster[i]);
  sim.start(seed,sides,{record:true,roster});
  sim.run(limit);
  const tape=sim.tape();
  return {seed,mask,limit,tick:sim.tick,winner:sim.winner,count:tape.commands.length,
    frames:frames.digest('hex'),actions:actions.digest('hex'),replay:tape.hash};
}
module.exports=run;
