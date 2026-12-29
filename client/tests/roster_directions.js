// Actual casts and movement orders. No editing projectiles or facings.
async () => {
  const view=RiftTest.view,rows=[],checks=[
    [0,'WER'],[3,'QE'],[4,'E'],[5,'QWER'],[8,'QWE'],[9,'Q']
  ];
  for(const [seat,letters] of checks){
    for(const letter of letters){
      const key='PQWER'.indexOf(letter);
      for(let quadrant=0;quadrant<4;quadrant++){
        const angle=Math.PI*(.25+.5*quadrant);
        const {scene,feed,report}=RosterReview.start(seat,key,angle);
        const dx=-Math.cos(angle),dy=Math.sin(angle);
        let best=-1,frames=0;
        for(let n=1;n<=scene.count;n++){
          const f=feed(n).frame;
          for(const shot of f.projectiles){
            if(shot.owner?.slot!==seat||shot.kind==='Attack')continue;
            if(!view.fx.drawn.has(shot))throw Error('missing '+scene.label);
            if(!view.fx.history.returning(shot)){
              best=Math.max(best,shot.dir.x*dx+shot.dir.y*dy);
              frames++
            }
          }
        }
        report();
        if(frames===0||best<.95)throw Error([scene.label,quadrant,best,frames].join(' '));
        rows.push({label:scene.label,quadrant,frames,best});
      }
      await new Promise(requestAnimationFrame)
    }
  }
  const ranks=[];
  for(const rank of [1,2,3]){
    const trial=RosterReview.start(2,4,undefined,rank);
    for(let tick=1;tick<=trial.scene.count;tick++)trial.feed(tick);
    ranks.push(trial.report().systems.find(k=>k.startsWith('r_buf')))
  }
  // Project the live axe socket and its pivot at equal height. Screen Y
  // runs downwards, so atan2(-dy, dx) increases for a counterclockwise arc.
  const axe={Q:[],W:[]};
  for(const key of [1,2])for(let quadrant=0;quadrant<4;quadrant++){
    const angle=Math.PI*(.25+.5*quadrant);
    const trial=RosterReview.start(6,key,angle),actor=view.actors.get(6);
    const joint=actor.root.getObjectByName('BuffBone_Cstm_Weapon_1'),tip=new THREE.Vector3();
    const heading=actor.lastHeading;
    if(-Math.sin(heading)*Math.cos(angle)+Math.cos(heading)*Math.sin(angle)<.98)
      throw Error('wrong heading in '+trial.scene.label);
    const turns=new Map();
    function record(name,a){
      const state=turns.get(name)??{last:a,arc:0,reverse:0};
      const d=Math.atan2(Math.sin(a-state.last),Math.cos(a-state.last));
      state.arc+=d;state.reverse+=Math.max(-d,0);state.last=a;
      turns.set(name,state)
    }
    const brush=view.fx.roster.packs.get('Darius'),floor=brush.floor;
    brush.floor=function(...args){
      if(args[0]==='q_ring'&&args[4]>0)record('ring'+args[1],args[6]);
      return floor.apply(this,args)
    };
    try{
      for(let n=0;n<=trial.scene.count*2;n++){
        trial.feed(n/2);
        if(actor.current.getClip().name!=='spell'+key)continue;
        joint.getWorldPosition(tip);
        const root=actor.root.position,o=view.project(root.x,root.z,tip.y),h=view.project(tip.x,tip.z,tip.y);
        record('axe',Math.atan2(o.y-h.y,h.x-o.x))
      }
    }finally{delete brush.floor}
    trial.report();
    const main=turns.get('axe');
    if(!main||main.arc<Math.PI*2||main.reverse>.28)throw Error(trial.scene.label+' reversed '+JSON.stringify(main));
    if(key===1)for(const i of [0,1,2,3,4]){
      const ring=turns.get('ring'+i);
      if(!ring||ring.arc<.6||ring.reverse>.001)throw Error('Q ring direction '+i)
    }
    axe[trial.scene.slot].push(Math.round(main.arc*180/Math.PI))
  }
  return {skills:rows.length/4,casts:rows.length,minDot:Math.min(...rows.map(r=>r.best)),ranks,axe}
}
